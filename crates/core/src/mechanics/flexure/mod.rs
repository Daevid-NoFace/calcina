//! Shared reduced-section mechanics for EC2 and GFRP flexure.

pub mod aci_flexure;
mod profiles;
mod resistance;
pub mod shear;
mod trace;

use std::fmt;

use crate::mesh::Mesh;
use crate::project::{Fire, Project, ProjectError, Shape};
use crate::reinforcement::{Bar, Materials, ReinforcementMaterial};
use crate::section::{Exposure, SLAB_STRIP};
use crate::standards::ec2_2004::{SteelStrengthCurve, SteelType, k_es, k_s};
use crate::standards::{aci_440_11, frp};

use super::equilibrium::{LAMBDA, ULTIMATE_STRAIN};
use super::geometry::WidthProfile;
use super::{
    BarLaw, Bending, CompressionBlock, Equilibrium, EquilibriumError, Field, ReducedSection,
    SteelBar, ThermalHistory, solve_with_laws,
};
use profiles::{Profiles, ZoneFrame};
use resistance::{check_demand, verified_class};

pub use resistance::{
    DemandCheck, FailureTime, ParametricLimits, Resistance, ResistancePoint, ResistanceSeries,
};
pub use trace::{BendingTrace, TraceInput, TraceStep};

/// Concrete retention threshold [°C], including the threshold itself.
const LEVEL: f64 = 500.0;
/// Room-temperature modulus of reinforcing steel [Pa], EN 1992-1-1:2004 §3.2.7(4).
const ES: f64 = 200e9;
/// Minimum tensile strain magnitude for curves 1 and 2 [–].
const TENSION_LIMIT: f64 = 0.02;
/// Stress multiplier for a narrowing compression zone [–], EN 1992-1-1:2004 §3.1.7(3).
const NARROWING_FACTOR: f64 = 0.9;

/// Invalid inputs to the mechanical calculations.
#[derive(Debug, Clone, PartialEq)]
pub enum InputError {
    /// The project is invalid.
    Project(ProjectError),
    /// The selected EC2 method applies to steel reinforcement only.
    UnsupportedGfrp,
    /// The GFRP method needs at least one longitudinal GFRP row.
    MissingLongitudinalGfrp,
    /// The GFRP stirrup design bend strength was not supplied.
    MissingBendStrength,
    /// The cylinder strength is outside the supported ACI range.
    AciConcreteStrength,
    /// A GFRP property cannot be represented in pascals.
    GfrpPropertyOverflow,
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
    /// An anchorage field has the wrong node count or a nonfinite value.
    InvalidAnchorageField {
        /// Member end, either `start` or `end`.
        end: &'static str,
        /// Elapsed fire time [min].
        minute: usize,
    },
    /// The series must cover every project minute, including zero.
    FrameCount,
    /// The requested trace minute lies outside the project duration.
    MinuteOutsideProject,
    /// The steel strength could not be represented in pascals.
    SteelStrengthOverflow,
    /// A parametric fire was given temperatures without their maxima.
    MissingHistory,
    /// The zone method was asked for a parametric fire.
    ZonesStandardFireOnly,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Project(e) => write!(f, "{e}"),
            Self::UnsupportedGfrp => {
                f.write_str("EC2 checks require steel reinforcement throughout")
            }
            Self::MissingLongitudinalGfrp => f.write_str("ACI checks require longitudinal GFRP"),
            Self::MissingBendStrength => {
                f.write_str("Shear with GFRP stirrups requires reinforcement.stirrups.f_fb_mpa")
            }
            Self::AciConcreteStrength => {
                f.write_str("ACI checks require a cylinder strength of 21–50 MPa")
            }
            Self::GfrpPropertyOverflow => {
                f.write_str("GFRP strength or modulus is too large to represent in pascals")
            }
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
            Self::InvalidAnchorageField { end, minute } => {
                write!(
                    f,
                    "invalid {end} anchorage temperature field at minute {minute}"
                )
            }
            Self::FrameCount => f.write_str("expected one frame per project minute including zero"),
            Self::MinuteOutsideProject => {
                f.write_str("trace minute is outside the project duration")
            }
            Self::SteelStrengthOverflow => {
                f.write_str("steel strength is too large to represent in pascals")
            }
            Self::MissingHistory => {
                f.write_str("parametric fire needs the maximum temperatures, see ThermalHistory")
            }
            Self::ZonesStandardFireOnly => f.write_str(
                "the zone method applies to standard fires only (EN 1992-1-2 §4.2.1 Note 1)",
            ),
        }
    }
}

impl std::error::Error for InputError {}

/// A longitudinal bar and its cached thermal interpolation weights.
pub(super) struct LocatedBar {
    geometry: Bar,
    triangle: usize,
    weights: [f64; 3],
}

impl LocatedBar {
    /// Locate the bar's thermal centre [m] using its zero-based project index.
    pub(super) fn new(mesh: &Mesh, bar: usize, geometry: Bar) -> Result<Self, InputError> {
        let [x, y] = geometry.thermal_xy;
        let (triangle, weights) = mesh
            .locate(x, y)
            .ok_or(InputError::BarOutsideMesh { bar })?;
        Ok(Self {
            geometry,
            triangle,
            weights,
        })
    }

    /// Bar-centre temperature [°C] from a nodal field [°C] on the original mesh.
    pub(super) fn temperature(&self, mesh: &Mesh, t: &[f64]) -> f64 {
        reinforcement_temperature(mesh, t, self.triangle, self.weights, self.geometry.material)
    }
}

// Keep convex interpolation inside the nodal range. One ULP above a
// uniform 20 °C would trigger Saafi's jump on either a bar or a stirrup.
fn reinforcement_temperature(
    mesh: &Mesh,
    t: &[f64],
    triangle: usize,
    weights: [f64; 3],
    material: ReinforcementMaterial,
) -> f64 {
    let temperature = mesh.eval(t, triangle, weights);
    if matches!(material, ReinforcementMaterial::Gfrp { .. }) {
        let [a, b, c] = mesh.triangles[triangle].map(|i| t[i]);
        temperature.clamp(a.min(b).min(c), a.max(b).max(c))
    } else {
        temperature
    }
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

#[derive(Clone, Copy)]
pub(super) enum Method {
    Isotherm500,
    Zones,
    Aci {
        /// Whitney depth ratio at crushing [–].
        beta: f64,
        rectangular: bool,
    },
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
    /// Fire curve. ISO 834 has R classes; parametric fires need temperature maxima.
    fire: Fire,
    slab_lateral_exposure: bool,
    slab_profile: Option<SlabProfile>,
    x_scale: f64,
    zones: Option<Profiles>,
    method: Method,
}

impl<'mesh> Flexure<'mesh> {
    /// Validates project inputs and prepares the bar temperature interpolation.
    pub(super) fn new(
        project: &Project,
        mesh: &'mesh Mesh,
        method: Method,
    ) -> Result<Self, InputError> {
        if project.duration_min == 0 {
            return Err(InputError::Project(ProjectError::InvalidDuration));
        }
        let section = project.section().map_err(InputError::Project)?;
        let zones = matches!(method, Method::Zones);
        if !matches!(method, Method::Aci { .. })
            && project.reinforcement.as_ref().is_some_and(|r| r.has_gfrp())
        {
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
                if let ReinforcementMaterial::Gfrp {
                    f_fu_mpa, e_f_mpa, ..
                } = geometry.material
                    && (!(f_fu_mpa * 1e6).is_finite() || !(e_f_mpa * 1e6).is_finite())
                {
                    return Err(InputError::GfrpPropertyOverflow);
                }
                bars.push(LocatedBar::new(mesh, bar, geometry)?);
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
            fire: project.fire,
            slab_lateral_exposure,
            slab_profile,
            x_scale: if is_slab { 1.0 / SLAB_STRIP } else { 1.0 },
            zones: profiles,
            method,
        })
    }

    /// Width [m] to classify with Table B.1. Only the 500 °C isotherm under the
    /// standard fire (EN 1992-1-2:2004 §1.6) has one.
    fn width_limit(&self) -> Option<f64> {
        (matches!(self.method, Method::Isotherm500) && self.fire == Fire::Iso834)
            .then_some(self.reference_width)
    }

    pub(super) fn point(
        &self,
        minute: usize,
        values: Field,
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
        let mut setbacks_m =
            matches!(self.method, Method::Zones).then(|| Vec::with_capacity(frames.len()));
        let mut points = Vec::with_capacity(frames.len());
        let mut thermal = ThermalHistory::new(self.fire);
        for (minute, values) in frames.iter().enumerate() {
            let frame = self.prepare(minute, thermal.advance(values.as_ref()))?;
            points.push(self.resistances(minute, frame.as_ref()));
            if let Some(history) = &mut setbacks_m {
                history.push(frame.and_then(|f| f.zones?.setbacks));
            }
        }
        let width_limit = self.width_limit();
        let cycle = resistance::FireCycle::from_frames(self.fire, self.reference_width, frames);
        Ok(ResistanceSeries {
            parametric_limits: cycle.map(|c| c.limits),
            demand: check_demand(&points, self.demand_knm, width_limit, cycle),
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
        temperature: Field,
        bending: Bending,
    ) -> Result<BendingTrace, InputError> {
        if minute > self.duration_min {
            return Err(InputError::MinuteOutsideProject);
        }
        let Some(frame) = self.prepare(minute, temperature)? else {
            return Ok(BendingTrace::slab_lateral_exposure(
                minute,
                bending,
                matches!(self.method, Method::Zones),
            ));
        };
        let result = self.direction(&frame, bending);
        Ok(trace::build(self, minute, bending, &frame, &result))
    }

    fn prepare(&self, minute: usize, t: Field) -> Result<Option<Frame>, InputError> {
        let valid = |values: &[f64]| {
            values.len() == self.mesh.nodes.len() && values.iter().all(|t| t.is_finite())
        };
        if !valid(t.current()) || !t.maximum().is_none_or(valid) {
            return Err(InputError::InvalidFrame { minute });
        }
        if matches!(self.fire, Fire::Parametric(_)) && t.maximum().is_none() {
            return Err(InputError::MissingHistory);
        }
        if self.slab_lateral_exposure {
            return Ok(None);
        }
        // A one-way slab is uniform across its width. Discard mesh-induced
        // lateral variation before extending the centreline profile to 1 m.
        let concrete = t.concrete();
        let slab_field = self
            .slab_profile
            .as_ref()
            .map(|slab| slab.project(self.mesh, concrete));
        let zones = self
            .zones
            .as_ref()
            .map(|profiles| profiles.evaluate(self.mesh, concrete, self.materials.aggregate));
        let section = match (&self.zones, &zones) {
            (Some(profiles), Some(zones)) => profiles.reduce(self.mesh, zones, self.x_scale),
            _ => Some(ReducedSection::through_isotherm(
                self.mesh,
                slab_field.as_deref().unwrap_or(concrete),
                LEVEL,
                self.x_scale,
            )),
        };
        let widths = if matches!(self.method, Method::Aci { .. }) {
            WidthProfile::default()
        } else {
            section
                .as_ref()
                .map(ReducedSection::width_profile)
                .unwrap_or_default()
        };
        let bars = self
            .bars
            .iter()
            .map(|bar| {
                let material = bar.geometry.material;
                let field = t.reinforcement(material, self.materials.steel);
                let temperature = bar.temperature(self.mesh, field);
                let around = self.mesh.eval(concrete, bar.triangle, bar.weights);
                ThermalBar::new(temperature, around, material, self.materials.steel)
            })
            .collect();
        Ok(Some(Frame {
            section,
            widths,
            bars,
            zones,
            uncut_rectangle: matches!(
                self.method,
                Method::Aci {
                    rectangular: true,
                    ..
                }
            ) && slab_field
                .as_deref()
                .unwrap_or(concrete)
                .iter()
                .all(|&value| value <= LEVEL),
        }))
    }

    fn direction(&self, frame: &Frame, bending: Bending) -> Direction {
        let mut selections = vec![CurveSelection::Proof; frame.bars.len()];
        let mut narrowing = None;
        let mut may_promote = true;
        let f_yk = self.materials.f_yk_mpa * 1e6;
        let concrete_strength = self.materials.f_ck_mpa * 1e6 * frame.concrete_factor();
        let ultimate = match self.method {
            Method::Aci { .. } => aci_440_11::ULTIMATE_STRAIN,
            _ => ULTIMATE_STRAIN,
        };

        let result = loop {
            let laws = self
                .bars
                .iter()
                .zip(&frame.bars)
                .zip(&selections)
                .map(|((bar, t), &selection)| t.law(bar.geometry, f_yk, selection));
            let factor = if narrowing.is_some() {
                NARROWING_FACTOR
            } else {
                1.0
            };
            let equilibrium = frame
                .section
                .as_ref()
                .ok_or(EquilibriumError::NoConcrete)
                .and_then(|section| {
                    solve_with_laws(
                        section,
                        laws,
                        ultimate,
                        |strain| match self.method {
                            Method::Aci { beta, .. } => {
                                aci_flexure::block(concrete_strength, beta, strain)
                            }
                            _ => CompressionBlock {
                                stress: factor * concrete_strength,
                                depth_factor: LAMBDA,
                            },
                        },
                        bending,
                    )
                });
            let Ok(state) = &equilibrium else {
                break equilibrium;
            };

            if narrowing.is_none() && !matches!(self.method, Method::Aci { .. }) {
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
            for ((selection, bar), thermal) in
                selections.iter_mut().zip(&state.bars).zip(&frame.bars)
            {
                if thermal.tension_factor.is_none() {
                    continue;
                }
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
        // A missing bracket is normally unresolved. In the GFRP method,
        // complete loss of the tensile reinforcement is a known zero instead.
        let no_tension = matches!(self.method, Method::Aci { .. })
            && matches!(result, Err(EquilibriumError::NoBracket))
            && frame
                .section
                .as_ref()
                .and_then(ReducedSection::y_bounds)
                .is_some_and(|[bottom, top]| {
                    !self.bars.iter().zip(&frame.bars).any(|(bar, t)| {
                        let y = bar.geometry.xy[1];
                        t.base_factor > 0.0
                            && t.modulus_factor > 0.0
                            && match bending {
                                Bending::Sagging => y < top,
                                Bending::Hogging => y > bottom,
                            }
                    })
                });
        Direction {
            result,
            selections,
            narrowing,
            no_tension,
        }
    }
}

struct Frame {
    section: Option<ReducedSection>,
    widths: WidthProfile,
    bars: Vec<ThermalBar>,
    zones: Option<ZoneFrame>,
    uncut_rectangle: bool,
}

impl Frame {
    fn concrete_factor(&self) -> f64 {
        self.zones.as_ref().map_or(1.0, ZoneFrame::concrete_factor)
    }
}

struct ThermalBar {
    /// Centre temperature [°C] that governs the bar's properties.
    temperature: f64,
    /// Whether the concrete at the bar centre has not been removed.
    in_retained_concrete: bool,
    /// Modulus ratio [–].
    modulus_factor: f64,
    /// Steel proof stress or GFRP tensile strength ratio [–].
    base_factor: f64,
    /// High-strain tension curve for steel only [–].
    tension_factor: Option<f64>,
}

impl ThermalBar {
    fn new(
        temperature: f64,
        concrete_temperature: f64,
        material: ReinforcementMaterial,
        steel: SteelType,
    ) -> Self {
        let in_retained_concrete = concrete_temperature <= LEVEL;
        match material {
            ReinforcementMaterial::Steel {} => Self {
                temperature,
                in_retained_concrete,
                modulus_factor: k_es(temperature, steel),
                base_factor: k_s(temperature, SteelStrengthCurve::ProofStress),
                tension_factor: Some(k_s(temperature, SteelStrengthCurve::Tension(steel))),
            },
            ReinforcementMaterial::Gfrp { model, .. } => Self {
                temperature,
                in_retained_concrete,
                modulus_factor: frp::k_e(temperature, model),
                base_factor: frp::k_f(temperature, model),
                tension_factor: None,
            },
        }
    }

    fn strength_factor(&self, selection: CurveSelection) -> f64 {
        match selection {
            CurveSelection::Tension => self.tension_factor.unwrap_or(self.base_factor),
            _ => self.base_factor,
        }
    }

    fn law(&self, bar: Bar, f_yk: f64, selection: CurveSelection) -> BarLaw {
        match bar.material {
            ReinforcementMaterial::Steel {} => BarLaw::Steel(SteelBar {
                bar,
                elastic_modulus: ES * self.modulus_factor,
                yield_strength: f_yk * self.strength_factor(selection),
            }),
            ReinforcementMaterial::Gfrp {
                f_fu_mpa, e_f_mpa, ..
            } => BarLaw::Gfrp {
                bar,
                elastic_modulus: e_f_mpa * 1e6 * self.modulus_factor,
                tensile_strength: f_fu_mpa * 1e6 * self.base_factor,
            },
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
    no_tension: bool,
}

impl Direction {
    fn resistance(&self, frame: &Frame) -> Resistance {
        if frame.section.is_none() {
            return Resistance::NoEffectiveConcrete;
        }
        match &self.result {
            Ok(eq) => Resistance::Calculated { moment: eq.moment },
            Err(EquilibriumError::NoConcrete) => Resistance::NoConcrete,
            Err(EquilibriumError::NoBracket) if self.no_tension => {
                Resistance::NoTensionReinforcement
            }
            Err(reason) => Resistance::Indeterminate { reason: *reason },
        }
    }
}
