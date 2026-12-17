//! Flexural resistance by the 500 °C isotherm method, EN 1992-1-2:2004 Annex B.1.

mod resistance;
mod trace;

use std::fmt;

use crate::mesh::Mesh;
use crate::project::{Project, ProjectError, Shape};
use crate::reinforcement::{Bar, Materials};
use crate::section::{Exposure, SLAB_STRIP};
use crate::standards::ec2_2004::{SteelStrengthCurve, SteelType, k_es, k_s};

use super::geometry::WidthProfile;
use super::{Bending, Equilibrium, EquilibriumError, ReducedSection, SteelBar, solve};
use resistance::{check_demand, verified_class};

pub use resistance::{DemandCheck, FailureTime, Resistance, ResistancePoint, ResistanceSeries};
pub use trace::{BendingTrace, TraceInput, TraceStep};

/// Concrete retention threshold [°C], including the threshold itself.
const LEVEL: f64 = 500.0;
/// Room-temperature modulus of reinforcing steel [Pa], EN 1992-1-1:2004 §3.2.7(4).
const ES: f64 = 200e9;
/// Minimum tensile strain magnitude for curves 1 and 2 [–].
const TENSION_LIMIT: f64 = 0.02;
/// Stress multiplier for a narrowing compression zone [–], EN 1992-1-1:2004 §3.1.7(3).
const NARROWING_FACTOR: f64 = 0.9;

/// Invalid inputs to the bending calculation.
#[derive(Debug, Clone, PartialEq)]
pub enum InputError {
    /// The project is invalid.
    Project(ProjectError),
    /// A valid project bar could not be located on the supplied thermal mesh.
    BarOutsideMesh {
        /// Zero-based index in the project's bar order.
        bar: usize,
    },
    /// The centreline of the slab strip is outside the supplied mesh.
    SlabCentreOutsideMesh,
    /// A frame must contain one finite nodal temperature [°C] per mesh node.
    InvalidFrame {
        /// Elapsed fire time [min].
        minute: usize,
    },
    /// The series must cover every project minute, including zero.
    FrameCount,
    /// The requested trace minute lies outside the project duration.
    MinuteOutsideProject,
    /// The steel strength could not be represented in pascals.
    SteelStrengthOverflow,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Project(e) => write!(f, "{e}"),
            Self::BarOutsideMesh { bar } => write!(f, "bar {bar} is outside the thermal mesh"),
            Self::SlabCentreOutsideMesh => {
                f.write_str("slab centreline is outside the thermal mesh")
            }
            Self::InvalidFrame { minute } => {
                write!(f, "invalid temperature frame at minute {minute}")
            }
            Self::FrameCount => f.write_str("expected one frame per project minute including zero"),
            Self::MinuteOutsideProject => {
                f.write_str("trace minute is outside the project duration")
            }
            Self::SteelStrengthOverflow => {
                f.write_str("steel strength is too large to represent in pascals")
            }
        }
    }
}

impl std::error::Error for InputError {}

struct LocatedBar {
    geometry: Bar,
    triangle: usize,
    weights: [f64; 3],
}

struct SlabProfile {
    samples: Vec<(usize, [f64; 3])>,
    node_rows: Vec<usize>,
}

impl SlabProfile {
    fn new(mesh: &Mesh) -> Result<Self, InputError> {
        let mut heights: Vec<_> = mesh.nodes.iter().map(|p| p[1]).collect();
        heights.sort_by(f64::total_cmp);
        heights.dedup();
        let samples = heights
            .iter()
            .map(|&y| {
                mesh.locate(SLAB_STRIP / 2.0, y)
                    .ok_or(InputError::SlabCentreOutsideMesh)
            })
            .collect::<Result<_, _>>()?;
        let node_rows = mesh
            .nodes
            .iter()
            .map(|p| heights.partition_point(|&y| y < p[1]))
            .collect();
        Ok(Self { samples, node_rows })
    }

    fn project(&self, mesh: &Mesh, field: &[f64]) -> Vec<f64> {
        let rows: Vec<_> = self
            .samples
            .iter()
            .map(|&(triangle, weights)| mesh.eval(field, triangle, weights))
            .collect();
        self.node_rows.iter().map(|&row| rows[row]).collect()
    }
}

/// Prepared isotherm calculation for a project and its thermal mesh.
///
/// The same mesh must have produced the supplied temperature fields. The
/// containing triangle and barycentric weights of each bar are located once.
pub struct Isotherm500<'mesh> {
    mesh: &'mesh Mesh,
    bars: Vec<LocatedBar>,
    materials: Materials,
    demand_knm: Option<f64>,
    duration_min: usize,
    reference_width: f64,
    slab_lateral_exposure: bool,
    slab_profile: Option<SlabProfile>,
    x_scale: f64,
}

impl<'mesh> Isotherm500<'mesh> {
    /// Validates project inputs and prepares the bar temperature interpolation.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        if project.duration_min == 0 {
            return Err(InputError::Project(ProjectError::InvalidDuration));
        }
        let section = project.section().map_err(InputError::Project)?;
        let is_slab = matches!(project.section, Shape::Slab { .. });
        let slab_lateral_exposure = is_slab
            && section
                .edges()
                .iter()
                .zip(section.edges().iter().cycle().skip(1))
                .any(|(a, b)| a.start[0] == b.start[0] && a.exposure != Exposure::Adiabatic);
        let reference_width = match project.section {
            Shape::Rect { b, .. } => b / 1000.0,
            Shape::Tee { bw, .. } | Shape::IBeam { bw, .. } => bw / 1000.0,
            Shape::Slab { .. } => 1.0,
        };
        let materials = project.materials.unwrap_or_default();
        if !(materials.f_yk_mpa * 1e6).is_finite() {
            return Err(InputError::SteelStrengthOverflow);
        }
        let mut bars = Vec::new();
        if !slab_lateral_exposure {
            for (bar, geometry) in project
                .longitudinal_bars()
                .map_err(InputError::Project)?
                .enumerate()
            {
                let [x, y] = geometry.thermal_xy;
                let (triangle, weights) = mesh
                    .locate(x, y)
                    .ok_or(InputError::BarOutsideMesh { bar })?;
                bars.push(LocatedBar {
                    geometry,
                    triangle,
                    weights,
                });
            }
        }
        let slab_profile = (is_slab && !slab_lateral_exposure)
            .then(|| SlabProfile::new(mesh))
            .transpose()?;
        Ok(Self {
            mesh,
            bars,
            materials,
            demand_knm: project.actions.and_then(|a| a.m_ed_fi_knm),
            duration_min: project.duration_min as usize,
            reference_width,
            slab_lateral_exposure,
            slab_profile,
            x_scale: if is_slab { 1.0 / SLAB_STRIP } else { 1.0 },
        })
    }

    /// Computes both directions for every minute from zero through the project duration.
    pub fn series(&self, frames: &[impl AsRef<[f64]>]) -> Result<ResistanceSeries, InputError> {
        if frames.len().checked_sub(1) != Some(self.duration_min) {
            return Err(InputError::FrameCount);
        }
        let points: Vec<_> = frames
            .iter()
            .enumerate()
            .map(|(minute, values)| {
                let frame = self.prepare(minute, values.as_ref())?;
                let resistance = |bending| match &frame {
                    Some(frame) => self.direction(frame, bending).resistance(),
                    None => Resistance::SlabLateralExposure,
                };
                Ok(ResistancePoint {
                    minute,
                    sagging: resistance(Bending::Sagging),
                    hogging: resistance(Bending::Hogging),
                })
            })
            .collect::<Result<_, InputError>>()?;
        Ok(ResistanceSeries {
            demand: check_demand(&points, self.demand_knm, self.reference_width),
            points,
            reference_width: self.reference_width,
            width_class_limit_min: verified_class(self.reference_width, f64::INFINITY),
        })
    }

    /// Computes a trace for the chosen minute and direction from its nodal temperatures [°C].
    pub fn trace(
        &self,
        minute: usize,
        temperature: &[f64],
        bending: Bending,
    ) -> Result<BendingTrace, InputError> {
        if minute > self.duration_min {
            return Err(InputError::MinuteOutsideProject);
        }
        let Some(frame) = self.prepare(minute, temperature)? else {
            return Ok(BendingTrace::slab_lateral_exposure(minute, bending));
        };
        let result = self.direction(&frame, bending);
        Ok(trace::build(self, minute, bending, &frame, &result))
    }

    fn prepare(&self, minute: usize, t: &[f64]) -> Result<Option<Frame>, InputError> {
        if t.len() != self.mesh.nodes.len() || t.iter().any(|t| !t.is_finite()) {
            return Err(InputError::InvalidFrame { minute });
        }
        if self.slab_lateral_exposure {
            return Ok(None);
        }
        // A one-way slab is uniform across its width. Discard mesh-induced
        // lateral variation before extending the centreline profile to 1 m.
        let slab_field = self
            .slab_profile
            .as_ref()
            .map(|slab| slab.project(self.mesh, t));
        let section = ReducedSection::through_isotherm(
            self.mesh,
            slab_field.as_deref().unwrap_or(t),
            LEVEL,
            self.x_scale,
        );
        let widths = section.width_profile();
        let bars = self
            .bars
            .iter()
            .map(|bar| {
                let temperature = self.mesh.eval(t, bar.triangle, bar.weights);
                let steel = self.materials.steel;
                ThermalBar {
                    temperature,
                    modulus_factor: k_es(temperature, steel),
                    proof_factor: k_s(temperature, SteelStrengthCurve::ProofStress),
                    tension_factor: k_s(temperature, SteelStrengthCurve::Tension(steel)),
                }
            })
            .collect();
        Ok(Some(Frame {
            section,
            widths,
            bars,
        }))
    }

    fn direction(&self, frame: &Frame, bending: Bending) -> Direction {
        let mut selections = vec![CurveSelection::Proof; frame.bars.len()];
        let mut narrowing = None;
        let mut may_promote = true;
        let mut steel: Vec<_> = self
            .bars
            .iter()
            .zip(&frame.bars)
            .map(|(bar, t)| SteelBar {
                bar: bar.geometry,
                elastic_modulus: ES * t.modulus_factor,
                yield_strength: 0.0,
            })
            .collect();
        let f_yk = self.materials.f_yk_mpa * 1e6;
        let f_ck = self.materials.f_ck_mpa * 1e6;

        let result = loop {
            for ((bar, t), selection) in steel.iter_mut().zip(&frame.bars).zip(&selections) {
                bar.yield_strength = f_yk * t.strength_factor(*selection);
            }
            let factor = if narrowing.is_some() {
                NARROWING_FACTOR
            } else {
                1.0
            };
            let equilibrium = solve(&frame.section, &steel, factor * f_ck, bending);
            let Ok(state) = &equilibrium else {
                break equilibrium;
            };

            if narrowing.is_none() {
                let depth = state.neutral_axis_depth;
                let (edge_width, max_width) = frame
                    .widths
                    .compression_widths(depth, bending == Bending::Sagging);
                // Ignore round-off from summing many small clipped fragments.
                if max_width - edge_width > self.reference_width * 1e-7 {
                    narrowing = Some(Narrowing {
                        depth,
                        edge_width,
                        max_width,
                    });
                    continue;
                }
            }

            let mut changed = false;
            for (selection, bar) in selections.iter_mut().zip(&state.bars) {
                let eligible = bar.strain <= -TENSION_LIMIT;
                let next = match *selection {
                    CurveSelection::Proof if may_promote && eligible => CurveSelection::Tension,
                    CurveSelection::Tension if !eligible => CurveSelection::Reverted,
                    current => current,
                };
                changed |= next != *selection;
                *selection = next;
            }
            may_promote = false;
            if !changed {
                break equilibrium;
            }
        };
        Direction {
            result,
            selections,
            narrowing,
        }
    }
}

struct Frame {
    section: ReducedSection,
    widths: WidthProfile,
    bars: Vec<ThermalBar>,
}

struct ThermalBar {
    temperature: f64,
    modulus_factor: f64,
    proof_factor: f64,
    tension_factor: f64,
}

impl ThermalBar {
    fn strength_factor(&self, selection: CurveSelection) -> f64 {
        match selection {
            CurveSelection::Tension => self.tension_factor,
            _ => self.proof_factor,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CurveSelection {
    Proof,
    Tension,
    Reverted,
}

impl CurveSelection {
    fn number(self, steel: SteelType) -> f64 {
        match (self, steel) {
            (Self::Tension, SteelType::HotRolled) => 1.0,
            (Self::Tension, SteelType::ColdWorked) => 2.0,
            _ => 3.0,
        }
    }
}

struct Narrowing {
    depth: f64,
    edge_width: f64,
    max_width: f64,
}

struct Direction {
    result: Result<Equilibrium, EquilibriumError>,
    selections: Vec<CurveSelection>,
    narrowing: Option<Narrowing>,
}

impl Direction {
    fn resistance(&self) -> Resistance {
        match &self.result {
            Ok(eq) => Resistance::Calculated { moment: eq.moment },
            Err(EquilibriumError::NoConcrete) => Resistance::NoConcrete,
            Err(reason) => Resistance::Indeterminate { reason: *reason },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    fn rectangle() -> Project {
        Project::from_json(
            r#"{
            "version":2,"section":{"rect":{"b":300,"h":500}},"fire":"iso834","duration_min":1,
            "reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":40}]}
        }"#,
        )
        .unwrap()
    }

    fn step<'a>(trace: &'a BendingTrace, quantity: &str) -> &'a TraceStep {
        trace
            .steps
            .iter()
            .find(|step| step.quantity == quantity)
            .unwrap()
    }

    fn input(step: &TraceStep, key: &str) -> f64 {
        step.inputs
            .iter()
            .find(|i| i.quantity == key)
            .unwrap()
            .value
    }

    fn close(got: f64, expected: f64, tol: f64) {
        assert!((got - expected).abs() <= tol, "{got} vs {expected}");
    }

    #[test]
    fn imposed_hot_band_keeps_bars_outside_concrete_and_matches_hand_moment() {
        // Maximum measured moment error across the two steel types: 7.46e-11 relative.
        for (steel, multiplier, curve) in [
            (SteelType::HotRolled, 0.749, 1.0),
            (SteelType::ColdWorked, 0.643, 2.0),
        ] {
            let mut project = rectangle();
            project.materials = Some(Materials {
                steel,
                ..Materials::default()
            });
            let mesh = project.section().unwrap().mesh(0.03);
            // 500 °C at y = 0.05, 510 °C at the bars at y = 0.04.
            let t: Vec<_> = mesh.nodes.iter().map(|p| 550.0 - 1000.0 * p[1]).collect();
            let trace = Isotherm500::new(&project, &mesh)
                .unwrap()
                .trace(1, &t, Bending::Sagging)
                .unwrap();
            let tension = 3.0 * PI * 0.008_f64.powi(2) * 500e6 * multiplier;
            let block_height = tension / (30e6 * 0.3);
            let expected = tension * (0.46 - block_height / 2.0);
            let got = trace.resistance.moment().unwrap();
            eprintln!(
                "{steel:?} hand comparison: relative error {:.3e}",
                ((got - expected) / expected).abs()
            );
            close(got, expected, 1e-6 * expected);
            close(
                step(&trace, "retained_concrete_area").value,
                0.3 * 0.45,
                1e-10,
            );
            close(step(&trace, "bar_temperature").value, 510.0, 1e-10);
            close(
                step(&trace, "steel_strength_factor").value,
                multiplier,
                1e-12,
            );
            assert_eq!(input(step(&trace, "steel_strength_factor"), "curve"), curve);
            assert!(step(&trace, "bar_strain").value <= -0.02);
        }
    }

    #[test]
    fn bar_promotions_that_fail_strain_check_are_not_repeated() {
        let mut project = rectangle();
        project.reinforcement.as_mut().unwrap().bottom[0].diameter_mm = 24.0;
        let mesh = project.section().unwrap().mesh(0.04);
        let trace = Isotherm500::new(&project, &mesh)
            .unwrap()
            .trace(1, &vec![450.0; mesh.nodes.len()], Bending::Sagging)
            .unwrap();
        let factor = step(&trace, "steel_strength_factor");
        close(factor.value, 0.635, 1e-12);
        assert_eq!(input(factor, "curve"), 3.0);
        assert_eq!(input(factor, "reverted_to_curve_3"), 1.0);
        // Returning to curve 3 restores eligibility, but promotion is one-shot.
        assert!(step(&trace, "bar_strain").value <= -0.02);
    }

    #[test]
    fn isotherm_plateau_is_retained_and_all_hot_concrete_gives_zero() {
        let project = rectangle();
        let mesh = project.section().unwrap().mesh(0.04);
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let t = vec![500.0; mesh.nodes.len()];
        let at_limit = method.trace(0, &t, Bending::Sagging).unwrap();
        assert_eq!(step(&at_limit, "concrete_narrowing_factor").value, 1.0);
        close(step(&at_limit, "retained_concrete_area").value, 0.15, 1e-12);
        assert!(at_limit.resistance.moment().unwrap() > 0.0);
        assert!(crate::contour::isotherm(&mesh, &t, 500.0).is_empty());
        let hotter = method
            .trace(1, &vec![501.0; mesh.nodes.len()], Bending::Sagging)
            .unwrap();
        assert_eq!(hotter.resistance, Resistance::NoConcrete);
    }

    #[test]
    fn narrowing_is_recorded_and_changes_the_block_stress() {
        let project = rectangle();
        let mesh = project.section().unwrap().mesh(0.031);
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| 500.0 + 1000.0 * (p[0] + p[1] - 0.6))
            .collect();
        let trace = Isotherm500::new(&project, &mesh)
            .unwrap()
            .trace(1, &t, Bending::Sagging)
            .unwrap();
        let factor = step(&trace, "concrete_narrowing_factor");
        assert_eq!(factor.value, 0.9);
        close(input(factor, "extreme_width_m"), 0.1, 1e-8);
        let depth = input(factor, "trigger_depth_m");
        close(
            input(factor, "max_compression_width_m"),
            (0.1 + depth).min(0.3),
            1e-8,
        );
        close(step(&trace, "concrete_block_stress").value, 27e6, 1e-6);
        for strain in trace.steps.iter().filter(|s| s.quantity == "bar_strain") {
            let bar = input(strain, "bar");
            let curve = trace
                .steps
                .iter()
                .find(|s| s.quantity == "steel_strength_factor" && input(s, "bar") == bar)
                .unwrap();
            assert!(input(curve, "curve") == 3.0 || strain.value <= -0.02);
        }
    }

    #[test]
    fn slab_scales_area_to_one_metre_and_rejects_lateral_heat_exchange() {
        let mut project = rectangle();
        project.section = Shape::Slab { h: 200.0 };
        let mesh = project.section().unwrap().mesh(0.02);
        let t = vec![20.0; mesh.nodes.len()];
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let trace = method.trace(0, &t, Bending::Sagging).unwrap();
        close(step(&trace, "reference_width").value, 1.0, 1e-12);
        close(step(&trace, "retained_concrete_area").value, 0.2, 1e-12);
        close(
            input(step(&trace, "bar_temperature"), "thermal_x_m"),
            0.005,
            1e-12,
        );
        project.exposure = Some(vec![
            Exposure::Fire,
            Exposure::Ambient,
            Exposure::Ambient,
            Exposure::Adiabatic,
        ]);
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let trace = method.trace(0, &t, Bending::Sagging).unwrap();
        assert_eq!(trace.resistance, Resistance::SlabLateralExposure);
        assert_eq!(step(&trace, "slab_adiabatic_laterals").value, 0.0);
        let series = method.series(&[&t, &t]).unwrap();
        assert!(
            series
                .points
                .iter()
                .all(|p| p.sagging == Resistance::SlabLateralExposure
                    && p.hogging == Resistance::SlabLateralExposure)
        );
    }
}
