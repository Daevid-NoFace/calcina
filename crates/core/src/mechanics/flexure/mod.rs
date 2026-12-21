//! Shared mechanics for the Annex B reduced-section methods.

mod profiles;
mod resistance;
pub mod shear;
mod trace;

use std::fmt;

use crate::mesh::Mesh;
use crate::project::{Project, ProjectError, Shape};
use crate::reinforcement::{Bar, Materials};
use crate::section::{Exposure, SLAB_STRIP};
use crate::standards::ec2_2004::{SteelStrengthCurve, SteelType, k_es, k_s};

use super::geometry::WidthProfile;
use super::{Bending, Equilibrium, EquilibriumError, ReducedSection, SteelBar, solve};
use profiles::{Profiles, ZoneFrame};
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
    /// The current resistance methods apply to steel reinforcement only.
    UnsupportedGfrp,
    /// A valid project bar could not be located on the supplied thermal mesh.
    BarOutsideMesh {
        /// Zero-based index in the project's bar order.
        bar: usize,
    },
    /// The centreline of the slab strip is outside the supplied mesh.
    SlabCentreOutsideMesh,
    /// The inward normal could not be sampled on the supplied mesh.
    ZoneProfileOutsideMesh {
        /// Zero-based index of the normalized exposed edge.
        edge: usize,
    },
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
            Self::UnsupportedGfrp => f.write_str(
                "GFRP mechanical checks are not yet supported. Thermal analysis remains available.",
            ),
            Self::BarOutsideMesh { bar } => write!(f, "bar {bar} is outside the thermal mesh"),
            Self::SlabCentreOutsideMesh => {
                f.write_str("slab centreline is outside the thermal mesh")
            }
            Self::ZoneProfileOutsideMesh { edge } => {
                write!(
                    f,
                    "zone profile for edge {edge} is outside the thermal mesh"
                )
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

/// Prepared calculation for a project and its thermal mesh.
///
/// The same mesh must have produced the supplied temperature fields. The
/// containing triangle and barycentric weights of each bar are located once.
pub(super) struct Flexure<'mesh> {
    mesh: &'mesh Mesh,
    bars: Vec<LocatedBar>,
    materials: Materials,
    demand_knm: Option<f64>,
    duration_min: usize,
    reference_width: f64,
    slab_lateral_exposure: bool,
    slab_profile: Option<SlabProfile>,
    x_scale: f64,
    zones: Option<Profiles>,
    zone_method: bool,
}

impl<'mesh> Flexure<'mesh> {
    /// Validates project inputs and prepares the bar temperature interpolation.
    pub(super) fn new(
        project: &Project,
        mesh: &'mesh Mesh,
        zones: bool,
    ) -> Result<Self, InputError> {
        if project.duration_min == 0 {
            return Err(InputError::Project(ProjectError::InvalidDuration));
        }
        let section = project.section().map_err(InputError::Project)?;
        if project.reinforcement.as_ref().is_some_and(|r| r.has_gfrp()) {
            return Err(InputError::UnsupportedGfrp);
        }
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
        let slab_profile = (is_slab && !slab_lateral_exposure && !zones)
            .then(|| SlabProfile::new(mesh))
            .transpose()?;
        let profiles = (zones && !slab_lateral_exposure)
            .then(|| Profiles::new(section, mesh, is_slab))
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
            zones: profiles,
            zone_method: zones,
        })
    }

    pub(super) fn point(
        &self,
        minute: usize,
        values: &[f64],
    ) -> Result<ResistancePoint, InputError> {
        if minute > self.duration_min {
            return Err(InputError::MinuteOutsideProject);
        }
        let frame = self.prepare(minute, values)?;
        Ok(self.resistances(minute, frame.as_ref()))
    }

    fn resistances(&self, minute: usize, frame: Option<&Frame>) -> ResistancePoint {
        let resistance = |bending| match frame {
            Some(frame) => self.direction(frame, bending).resistance(frame),
            None => Resistance::SlabLateralExposure,
        };
        ResistancePoint {
            minute,
            sagging: resistance(Bending::Sagging),
            hogging: resistance(Bending::Hogging),
        }
    }

    /// Computes both directions for every minute from zero through the project duration.
    pub(super) fn series(
        &self,
        frames: &[impl AsRef<[f64]>],
    ) -> Result<ResistanceSeries, InputError> {
        if frames.len().checked_sub(1) != Some(self.duration_min) {
            return Err(InputError::FrameCount);
        }
        let mut setbacks_m = self.zone_method.then(|| Vec::with_capacity(frames.len()));
        let mut points = Vec::with_capacity(frames.len());
        for (minute, values) in frames.iter().enumerate() {
            let frame = self.prepare(minute, values.as_ref())?;
            points.push(self.resistances(minute, frame.as_ref()));
            if let Some(history) = &mut setbacks_m {
                history.push(frame.and_then(|f| f.zones?.setbacks));
            }
        }
        let width_limit = (!self.zone_method).then_some(self.reference_width);
        Ok(ResistanceSeries {
            demand: check_demand(&points, self.demand_knm, width_limit),
            points,
            setbacks_m,
            reference_width: self.reference_width,
            width_class_limit_min: width_limit
                .and_then(|width| verified_class(width, f64::INFINITY)),
        })
    }

    /// Computes a trace for the chosen minute and direction from its nodal temperatures [°C].
    pub(super) fn trace(
        &self,
        minute: usize,
        temperature: &[f64],
        bending: Bending,
    ) -> Result<BendingTrace, InputError> {
        if minute > self.duration_min {
            return Err(InputError::MinuteOutsideProject);
        }
        let Some(frame) = self.prepare(minute, temperature)? else {
            return Ok(BendingTrace::slab_lateral_exposure(
                minute,
                bending,
                self.zone_method,
            ));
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
        let zones = self
            .zones
            .as_ref()
            .map(|profiles| profiles.evaluate(self.mesh, t, self.materials.aggregate));
        let section = match (&self.zones, &zones) {
            (Some(profiles), Some(zones)) => profiles.reduce(self.mesh, zones, self.x_scale),
            _ => Some(ReducedSection::through_isotherm(
                self.mesh,
                slab_field.as_deref().unwrap_or(t),
                LEVEL,
                self.x_scale,
            )),
        };
        let widths = section
            .as_ref()
            .map(ReducedSection::width_profile)
            .unwrap_or_default();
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
            zones,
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
        let concrete_strength = self.materials.f_ck_mpa * 1e6 * frame.concrete_factor();

        let result = loop {
            for ((bar, t), selection) in steel.iter_mut().zip(&frame.bars).zip(&selections) {
                bar.yield_strength = f_yk * t.strength_factor(*selection);
            }
            let factor = if narrowing.is_some() {
                NARROWING_FACTOR
            } else {
                1.0
            };
            let equilibrium = frame
                .section
                .as_ref()
                .ok_or(EquilibriumError::NoConcrete)
                .and_then(|section| solve(section, &steel, factor * concrete_strength, bending));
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
    section: Option<ReducedSection>,
    widths: WidthProfile,
    bars: Vec<ThermalBar>,
    zones: Option<ZoneFrame>,
}

impl Frame {
    fn concrete_factor(&self) -> f64 {
        self.zones.as_ref().map_or(1.0, ZoneFrame::concrete_factor)
    }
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
    fn resistance(&self, frame: &Frame) -> Resistance {
        if frame.section.is_none() {
            return Resistance::NoEffectiveConcrete;
        }
        match &self.result {
            Ok(eq) => Resistance::Calculated { moment: eq.moment },
            Err(EquilibriumError::NoConcrete) => Resistance::NoConcrete,
            Err(reason) => Resistance::Indeterminate { reason: *reason },
        }
    }
}
