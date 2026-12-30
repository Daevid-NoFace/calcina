//! One-way shear on the 500 °C reduced section. Both methods locate
//! point P from their own ultimate bending equilibrium.

mod aci;
#[cfg(test)]
mod thesis;

use super::{
    Bending, EquilibriumError, Field, Flexure, Frame, Mesh, Method, Project, SLAB_STRIP,
    SteelStrengthCurve, ThermalHistory, TraceStep, reinforcement_temperature,
    resistance::{FireCycle, ParametricLimits, first_failure},
};
pub use super::{FailureTime, InputError};
use crate::reinforcement::Stirrups;
use crate::standards::ec2_2004::k_s_interpolation;
use serde::Serialize;
use std::f64::consts::PI;

const CONCRETE: &str = "ec2_1_1.6_2_2";
const TRUSS: &str = "ec2_1_1.6_2_3";
const LINKS: &str = "ec2_1_2.d_3";

/// Prepared shear calculation, reusing the thermal mesh for every minute.
pub struct Shear<'mesh> {
    flexure: Flexure<'mesh>,
    stirrups: Option<Stirrups>,
    /// Original web centre [m].
    centre: f64,
    /// Design shear [kN].
    demand_kn: Option<f64>,
}

/// Governing mechanism or cause of an unresolved calculation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// EN 1992-1-1 (6.2).
    Concrete,
    /// EN 1992-1-1 (6.8).
    Stirrups,
    /// EN 1992-1-1 (6.9).
    Strut,
    /// Nominal concrete plus vertical reinforcement contribution, including bare sections.
    NominalShear,
    /// ACI 440.11-22 §22.5.1.2 web limit.
    WebLimit,
    /// Complete loss of active longitudinal tension reinforcement.
    NoTensionReinforcement,
    /// The entire concrete section exceeds 500 °C.
    NoConcrete,
    /// Unsupported lateral heating of a one-way slab.
    SlabLateralExposure,
    /// No reliable neutral axis.
    Equilibrium(EquilibriumError),
    /// The elastic cracked section did not reach first-moment equilibrium.
    CrackedEquilibrium,
    /// No longitudinal tension steel to define the effective depth.
    NoTensionSteel,
    /// The centroid of tension reinforcement is beyond the retained tension face.
    NegativeCover,
    /// The reference point is outside the thermal mesh.
    PointOutsideMesh,
}

/// Calculation evidence for one bending direction.
#[derive(Debug, Serialize)]
pub struct DirectionTrace {
    /// Tension face selected by the bending direction.
    pub bending: Bending,
    /// Governing mechanism or unresolved condition.
    pub outcome: Outcome,
    /// Shear resistance [N], absent for unresolved conditions.
    pub resistance_n: Option<f64>,
    /// Clause-linked intermediate results in calculation order.
    pub steps: Vec<TraceStep>,
}

/// Point P temperatures for each evaluated bending direction. They are the ones
/// that govern the leg, which under a cooling fire may exceed the current ones.
#[derive(Debug, Default, Serialize)]
pub struct LegTemperatures {
    /// Bottom tension, left to right [°C]. Absent if P was not evaluated.
    pub sagging: Option<Vec<f64>>,
    /// Top tension, left to right [°C]. Absent if P was not evaluated.
    pub hogging: Option<Vec<f64>>,
}

#[derive(Default)]
struct Evidence {
    steps: Option<Vec<TraceStep>>,
    temperatures: Vec<f64>,
}

impl Evidence {
    fn record(&mut self, step: impl FnOnce() -> TraceStep) {
        if let Some(steps) = &mut self.steps {
            steps.push(step());
        }
    }
}

struct Depths {
    /// Retained height [m].
    h: f64,
    /// Depth of the tensile centroid [m].
    d: f64,
    /// Depth of the ultimate neutral axis [m].
    x: f64,
    /// Compression face ordinate [m].
    face_y: f64,
    from_top: bool,
}

impl Depths {
    fn inward(&self) -> f64 {
        if self.from_top { -1.0 } else { 1.0 }
    }

    fn point_y(&self, steps: &mut Evidence) -> Result<f64, Outcome> {
        let Self { h, d, x, .. } = *self;
        if h - d < 0.0 {
            return Err(Outcome::NegativeCover);
        }
        let heff = (2.5 * (h - d)).min((h - x) / 3.0).min(h / 2.0);
        steps.record(|| {
            TraceStep::new("ec2_1_1.7_3_2", "effective_tension_height", heff, "m")
                .with("h_minus_d_m", h - d)
                .with("h_minus_x_m", h - x)
                .with("height_m", h)
        });
        Ok(self.face_y + self.inward() * (h - heff))
    }
}

struct Leg {
    number: u32,
    /// Position of point P [m].
    x: f64,
    /// Position of point P [m].
    y: f64,
    /// Sampling abscissa on the thermal mesh [m].
    thermal_x: f64,
    /// Temperature at P that governs the leg [°C].
    temperature: f64,
}

impl Leg {
    fn at_p(&self, step: TraceStep) -> TraceStep {
        step.with("leg", f64::from(self.number))
            .with("p_x_m", self.x)
            .with("p_y_m", self.y)
            .with("thermal_x_m", self.thermal_x)
            .with("temperature_c", self.temperature)
    }
}

/// Governing shear result at one minute.
#[derive(Debug, Serialize)]
pub struct ShearPoint {
    /// Elapsed time [min].
    pub minute: usize,
    /// Minimum over all required directions [N], absent if any is unknown.
    pub resistance_n: Option<f64>,
    /// Governing direction, with sagging first in a tie.
    pub governing: Option<Bending>,
    /// Governing stirrup temperatures [°C] at this minute.
    pub leg_temperatures: LegTemperatures,
}

/// Full trace, retaining valid directions even when the envelope is unknown.
#[derive(Debug, Serialize)]
pub struct ShearTrace {
    /// Governing result.
    pub point: ShearPoint,
    /// All directions required by the sign of the moment.
    pub directions: Vec<DirectionTrace>,
}

/// Shear resistance and demand check over the project duration.
#[derive(Debug, Serialize)]
pub struct ShearSeries {
    /// Applicability of the 500 °C reduced section under a parametric fire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parametric_limits: Option<ParametricLimits>,
    /// Samples including minute zero.
    pub points: Vec<ShearPoint>,
    /// Design action [kN].
    pub demand_kn: Option<f64>,
    /// First undershoot for positive demand, absent for zero or omitted demand.
    pub failure: Option<FailureTime>,
}

impl<'mesh> Shear<'mesh> {
    /// Prepare EN 1992-1-2 Annex D shear with Annex B.1 flexure for steel.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let flexure = Flexure::new(project, mesh, Method::Isotherm500)?;
        Ok(Self::with_flexure(project, flexure))
    }

    fn with_flexure(project: &Project, flexure: Flexure<'mesh>) -> Self {
        let centre = if flexure.slab_profile.is_some() {
            0.5
        } else {
            flexure.mesh.nodes.iter().map(|p| p[0]).fold(0.0, f64::max) / 2.0
        };
        Self {
            flexure,
            stirrups: project.reinforcement.as_ref().and_then(|r| r.stirrups),
            centre,
            demand_kn: project.actions.and_then(|a| a.v_ed_fi_kn),
        }
    }

    /// Check consecutive temperature frames [°C], starting at minute zero.
    pub fn series(&self, frames: &[impl AsRef<[f64]>]) -> Result<ShearSeries, InputError> {
        if frames.len().checked_sub(1) != Some(self.flexure.duration_min) {
            return Err(InputError::FrameCount);
        }
        let mut thermal = ThermalHistory::new(self.flexure.fire);
        let mut points = Vec::with_capacity(frames.len());
        for (minute, t) in frames.iter().enumerate() {
            points.push(self.point(minute, thermal.advance(t.as_ref()))?);
        }
        let cycle = FireCycle::from_frames(self.flexure.fire, self.flexure.reference_width, frames);
        let failure = self.demand_kn.filter(|v| *v > 0.0).map(|demand| {
            first_failure(
                points.iter().map(|p| p.resistance_n.map(|v| v / 1000.0)),
                demand,
                cycle,
            )
            .0
        });
        Ok(ShearSeries {
            parametric_limits: cycle.map(|c| c.limits),
            points,
            demand_kn: self.demand_kn,
            failure,
        })
    }

    /// Compute shear at one minute [min] from nodal temperatures [°C] without tracing.
    pub fn point<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<ShearPoint, InputError> {
        self.evaluate(minute, t.into(), false).map(|r| r.point)
    }

    /// Evaluate a single minute from nodal temperatures [°C].
    pub fn trace<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<ShearTrace, InputError> {
        self.evaluate(minute, t.into(), true)
    }

    fn evaluate(&self, minute: usize, t: Field, detailed: bool) -> Result<ShearTrace, InputError> {
        if minute > self.flexure.duration_min {
            return Err(InputError::MinuteOutsideProject);
        }
        let mut frame = self.flexure.prepare(minute, t)?;
        // ACI flexure alone never needs the width sweep. Build it once for both signs.
        if matches!(self.flexure.method, Method::Aci { .. })
            && let Some(frame) = &mut frame
            && let Some(section) = &frame.section
        {
            frame.widths = section.width_profile();
        }
        let moment = self.flexure.demand_knm.unwrap_or_default();
        let required: &[Bending] = if moment > 0.0 {
            &[Bending::Sagging]
        } else if moment < 0.0 {
            &[Bending::Hogging]
        } else {
            &[Bending::Sagging, Bending::Hogging]
        };
        let mut directions = Vec::new();
        let mut leg_temperatures = LegTemperatures::default();
        for &bending in required {
            let mut steps = Evidence {
                steps: detailed.then(Vec::new),
                ..Evidence::default()
            };
            let result = match &frame {
                Some(frame) => self.calculate(frame, bending, t, &mut steps),
                None => Err(Outcome::SlabLateralExposure),
            };
            let (outcome, resistance_n) = match result {
                Ok((_, v)) if !v.is_finite() => return Err(InputError::InvalidFrame { minute }),
                Ok((mechanism, v)) => (mechanism, Some(v)),
                Err(reason) => (reason, None),
            };
            if resistance_n.is_some() && !steps.temperatures.is_empty() {
                let target = match bending {
                    Bending::Sagging => &mut leg_temperatures.sagging,
                    Bending::Hogging => &mut leg_temperatures.hogging,
                };
                *target = Some(steps.temperatures);
            }
            directions.push(DirectionTrace {
                bending,
                outcome,
                resistance_n,
                steps: steps.steps.unwrap_or_default(),
            });
        }
        // None sorts first, so an unresolved direction always blocks the envelope.
        let governing = directions
            .iter()
            .min_by(|a, b| {
                a.resistance_n
                    .partial_cmp(&b.resistance_n)
                    .expect("finite shear resistances")
            })
            .expect("at least one direction");
        let point = ShearPoint {
            minute,
            resistance_n: governing.resistance_n,
            governing: governing.resistance_n.map(|_| governing.bending),
            leg_temperatures,
        };
        Ok(ShearTrace { point, directions })
    }

    fn retained_width(&self, frame: &Frame, from_top: bool, start: f64, end: f64) -> f64 {
        if self.flexure.slab_profile.is_some() {
            return 1.0;
        }
        let w = frame.widths.minimum_width(start, end, from_top);
        // Cancel residual floating-point noise from the width sweep at a tip.
        if w < self.flexure.reference_width * 1e-12 {
            0.0
        } else {
            w
        }
    }

    fn calculate(
        &self,
        frame: &Frame,
        bending: Bending,
        t: Field,
        steps: &mut Evidence,
    ) -> Result<(Outcome, f64), Outcome> {
        let Some([bottom, top]) = frame.section.as_ref().and_then(|s| s.y_bounds()) else {
            return Ok((Outcome::NoConcrete, 0.0));
        };
        let direction = self.flexure.direction(frame, bending);
        if direction.no_tension {
            return Ok((Outcome::NoTensionReinforcement, 0.0));
        }
        let eq = direction.result.map_err(Outcome::Equilibrium)?;
        let aci = matches!(self.flexure.method, Method::Aci { .. });
        let from_top = bending == Bending::Sagging;
        let inward = if from_top { -1.0 } else { 1.0 };
        let h = top - bottom;
        let x = eq.neutral_axis_depth;
        let mut area = 0.0;
        let mut first = 0.0;
        for (bar, state) in self.flexure.bars.iter().zip(&eq.bars) {
            if state.strain < 0.0 && (!aci || state.force < 0.0) {
                let a = PI * (bar.geometry.diameter / 2.0).powi(2);
                area += a;
                first += a * inward * (bar.geometry.xy[1] - eq.compression_y);
            }
        }
        if area == 0.0 && aci {
            return Ok((Outcome::NoTensionReinforcement, 0.0));
        }
        if area == 0.0 {
            return Err(Outcome::NoTensionSteel);
        }
        let d = first / area;
        let depths = Depths {
            h,
            d,
            x,
            face_y: eq.compression_y,
            from_top,
        };
        steps.record(|| {
            TraceStep::new(
                if aci { "calcina.gfrp_fire" } else { LINKS },
                "effective_depth",
                d,
                "m",
            )
            .with("height_m", h)
            .with("h_minus_d_m", h - d)
            .with("neutral_axis_depth_m", x)
            .with("compression_face_y_m", eq.compression_y)
            .with("isotherm_c", super::LEVEL)
        });
        if aci {
            return self.aci_resistance(frame, &depths, t, steps);
        }
        steps.record(|| {
            TraceStep::new(
                CONCRETE,
                "tension_area_anchorage_assumed_unverified",
                area,
                "m²",
            )
        });
        let width = |start, end| self.retained_width(frame, from_top, start, end);
        let fck = self.flexure.materials.f_ck_mpa;
        let concrete = concrete_resistance(width(x, h), d, area, fck, steps);
        let Some(links) = self.stirrups else {
            return Ok((Outcome::Concrete, concrete));
        };
        let y = depths.point_y(steps)?;
        let z = 0.9 * d;
        let cot = links.theta_deg.to_radians().tan().recip();
        let bw = width(d - z, d);
        let nu = 0.6 * (1.0 - fck / 250.0);
        let limit = bw * z * nu * fck * 1e6 / (cot + cot.recip());
        steps.record(|| {
            TraceStep::new(TRUSS, "v_rd_max", limit, "N")
                .with("web_width_m", bw)
                .with("z_m", z)
                .with("theta_deg", links.theta_deg)
                .with("cot_theta", cot)
                .with("alpha_cw", 1.0)
                .with("nu_1", nu)
                .with("f_ck_mpa", fck)
                .with("gamma_c_fi", 1.0)
        });
        let area = PI * (links.diameter_mm / 2000.0).powi(2);
        let fyk = self.flexure.materials.f_yk_mpa * 1e6;
        let steel = self.leg_sum(links, y, t, steps, |leg, steps| {
            let interpolation = k_s_interpolation(leg.temperature, SteelStrengthCurve::ProofStress);
            let ks = interpolation.value;
            let v = area * ks * fyk * z * cot / (links.spacing_mm / 1000.0);
            steps.record(|| {
                leg.at_p(
                    TraceStep::new(LINKS, "leg_contribution", v, "N").interpolated(interpolation),
                )
                .with("curve", 3.0)
                .with("k_s", ks)
                .with("area_m2", area)
                .with("f_yk_pa", fyk)
                .with("gamma_s_fi", 1.0)
            });
            v
        })?;
        steps.record(|| {
            TraceStep::new(TRUSS, "v_rd_s", steel, "N")
                .with("z_m", z)
                .with("cot_theta", cot)
                .with("spacing_mm", links.spacing_mm)
                .with("legs", f64::from(links.legs))
        });
        Ok(if steel <= limit {
            (Outcome::Stirrups, steel)
        } else {
            (Outcome::Strut, limit)
        })
    }

    fn leg_sum(
        &self,
        links: Stirrups,
        y: f64,
        t: Field,
        steps: &mut Evidence,
        contribution: impl Fn(Leg, &mut Evidence) -> f64,
    ) -> Result<f64, Outcome> {
        let half_span = self.flexure.reference_width / 2.0
            - (links.cover_mm + links.diameter_mm / 2.0) / 1000.0;
        let field = t.reinforcement(links.material, self.flexure.materials.steel);
        let mut sum = 0.0;
        for i in 0..links.legs {
            let x =
                self.centre + half_span * (2.0 * f64::from(i) / f64::from(links.legs - 1) - 1.0);
            let thermal_x = if self.flexure.slab_profile.is_some() {
                SLAB_STRIP / 2.0
            } else {
                x
            };
            let mesh = self.flexure.mesh;
            let (triangle, weights) = mesh.locate(thermal_x, y).ok_or(Outcome::PointOutsideMesh)?;
            let temperature =
                reinforcement_temperature(mesh, field, triangle, weights, links.material);
            steps.temperatures.push(temperature);
            sum += contribution(
                Leg {
                    number: i + 1,
                    x,
                    y,
                    thermal_x,
                    temperature,
                },
                steps,
            );
        }
        Ok(sum)
    }
}

/// Expressions (6.2a,b) and (6.3N), zero axial force, fire partial factor 1.
fn concrete_resistance(bw: f64, d: f64, area: f64, fck: f64, steps: &mut Evidence) -> f64 {
    if bw == 0.0 {
        steps.record(|| {
            TraceStep::new(CONCRETE, "v_rd_c", 0.0, "N").with("zero_tension_width_m", 0.0)
        });
        return 0.0;
    }
    let rho = (area / (bw * d)).min(0.02);
    let k = (1.0 + (0.2 / d).sqrt()).min(2.0);
    let v_min = 0.035 * k.powf(1.5) * fck.sqrt();
    let stress = 0.18 * k * (100.0 * rho * fck).cbrt();
    let v = stress.max(v_min) * 1e6 * bw * d;
    steps.record(|| {
        TraceStep::new(CONCRETE, "v_rd_c", v, "N")
            .with("tension_width_m", bw)
            .with("d_m", d)
            .with("rho_l", rho)
            .with("k", k)
            .with("f_ck_mpa", fck)
            .with("gamma_c_fi", 1.0)
            .with("c_rd_c", 0.18)
            .with("sigma_cp_mpa", 0.0)
            .with("stress_mpa", stress)
            .with("v_min_mpa", v_min)
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::history::parametric_fire;
    use crate::project::Shape;
    use crate::reinforcement::Materials;
    use crate::standards::ec2_2004::SteelType;

    fn beam() -> Project {
        Project::from_json(
            r#"{
            "version":2,"section":{"rect":{"b":300,"h":500}},"fire":"iso834","duration_min":1,
            "actions":{"m_ed_fi_knm":50,"v_ed_fi_kn":130},
            "reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":40}],
            "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":26}}
        }"#,
        )
        .unwrap()
    }

    fn step<'a>(dir: &'a DirectionTrace, key: &str) -> &'a TraceStep {
        dir.steps.iter().find(|s| s.quantity == key).unwrap()
    }

    fn input(step: &TraceStep, key: &str) -> f64 {
        step.inputs
            .iter()
            .find(|i| i.quantity == key)
            .unwrap()
            .value
    }

    fn check(value: f64, expected: f64) {
        // Measured peak relative error 2.67e-15, including failure interpolation.
        let error = (value / expected - 1.0).abs();
        assert!(error < 3.4e-15, "{value} vs {expected}: {error}");
    }

    #[test]
    fn hand_checks_cold_and_asymmetric_links_and_failure() {
        let project = beam();
        let mesh = project.section().unwrap().mesh(0.025);
        let shear = Shear::new(&project, &mesh).unwrap();
        let cold = vec![20.0; mesh.nodes.len()];
        // d = 460 mm, z = 414 mm. k = 1 + sqrt(200/460), A_sl = 192π mm².
        // (6.2a) governs over 56.549 kN. (6.9): 300·414·0.528·30/2 N.
        let trace = shear.trace(0, &cold).unwrap();
        let dir = &trace.directions[0];
        check(step(dir, "v_rd_c").value, 97199.04323004348);
        check(step(dir, "v_rd_max").value, 983664.0);
        // Each Ø8 leg: 16π·500·414/150 N. h_c,eff = 2.5·40 = 100 mm.
        let leg = 69366.36579126262;
        check(trace.point.resistance_n.unwrap(), 2.0 * leg);
        let hot: Vec<_> = mesh
            .nodes
            .iter()
            .map(|&[x, y]| 100.0 + 1250.0 * (x - 0.03) + 100.0 * (y - 0.1))
            .collect();
        let trace = shear.trace(1, &hot).unwrap();
        let dir = &trace.directions[0];
        let legs: Vec<_> = dir
            .steps
            .iter()
            .filter(|s| s.quantity == "leg_contribution")
            .collect();
        assert_eq!(legs.len(), 2);
        for (i, (x, temp, ks)) in [(0.03, 100.0, 1.0), (0.27, 400.0, 0.70)]
            .into_iter()
            .enumerate()
        {
            check(input(legs[i], "p_x_m"), x);
            check(input(legs[i], "p_y_m"), 0.1);
            check(input(legs[i], "temperature_c"), temp);
            check(input(legs[i], "k_s"), ks);
            check(legs[i].value, leg * ks);
        }
        check(trace.point.resistance_n.unwrap(), 1.7 * leg);
        let series = shear.series(&[cold, hot]).unwrap();
        let Some(FailureTime::Failed { minute }) = series.failure else {
            panic!("expected failure");
        };
        check(minute, (2.0 * leg - 130000.0) / (0.3 * leg));
    }

    #[test]
    fn hot_links_can_govern_below_concrete_and_a_moving_point_follows_the_cut() {
        let mut p = beam();
        p.actions.as_mut().unwrap().v_ed_fi_kn = None;
        let mesh = p.section().unwrap().mesh(0.01);
        let shear = Shear::new(&p, &mesh).unwrap();
        let hot = vec![500.0; mesh.nodes.len()];
        let dir = &shear.trace(0, &hot).unwrap().directions[0];
        assert!(dir.resistance_n.unwrap() < step(dir, "v_rd_c").value);
        check(dir.resistance_n.unwrap(), 2.0 * 69366.36579126262 * 0.57);
        // The bottom 20 mm are removed. P moves to 20 + 2.5(40 - 20) = 70 mm.
        let cut: Vec<_> = mesh.nodes.iter().map(|p| 520.0 - 1000.0 * p[1]).collect();
        let trace = shear.trace(1, &cut).unwrap();
        let leg = step(&trace.directions[0], "leg_contribution");
        check(input(leg, "p_y_m"), 0.07);
        check(input(leg, "temperature_c"), 450.0);
        assert!(shear.series(&[hot, cut]).unwrap().failure.is_none());
    }

    #[test]
    fn envelope_selects_weaker_direction_and_all_hot_concrete_gives_zero() {
        let mut p = beam();
        p.actions = None;
        let r = p.reinforcement.as_mut().unwrap();
        r.top = r.bottom.clone();
        r.top[0].a_mm = 55.0;
        r.top[0].diameter_mm = 24.0;
        r.bottom[0].diameter_mm = 24.0;
        let mesh = p.section().unwrap().mesh(0.025);
        let shear = Shear::new(&p, &mesh).unwrap();
        let trace = shear.trace(0, &vec![20.0; mesh.nodes.len()]).unwrap();
        assert_eq!(trace.point.governing, Some(Bending::Hogging));
        assert!(
            trace.directions[1].resistance_n.unwrap() < trace.directions[0].resistance_n.unwrap()
        );
        let trace = shear.trace(1, &vec![501.0; mesh.nodes.len()]).unwrap();
        assert_eq!(trace.point.resistance_n, Some(0.0));
        assert!(
            trace
                .directions
                .iter()
                .all(|d| d.outcome == Outcome::NoConcrete)
        );
    }

    #[test]
    fn pointed_tension_face_gives_known_zero_without_dividing_by_width() {
        let mut project = beam();
        project.reinforcement.as_mut().unwrap().stirrups = None;
        let mesh = Mesh::rectangle(0.3, 0.5, 12, 20);
        let shear = Shear::new(&project, &mesh).unwrap();
        let cold = vec![20.0; mesh.nodes.len()];
        check(
            shear.trace(0, &cold).unwrap().point.resistance_n.unwrap(),
            97199.04323004348,
        );
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|&[x, y]| 500.0 + 100.0 * ((x - 0.15).abs() - y))
            .collect();
        let trace = shear.trace(1, &t).unwrap();
        assert_eq!(trace.point.resistance_n, Some(0.0));
        let v = step(&trace.directions[0], "v_rd_c");
        assert_eq!(input(v, "zero_tension_width_m"), 0.0);
        assert!(serde_json::to_string(&trace).is_ok());
    }

    #[test]
    fn negative_cover_blocks_envelope_and_preserves_other_direction() {
        let mut p = beam();
        let r = p.reinforcement.as_mut().unwrap();
        r.top = r.bottom.clone();
        // Keep the neutral axis below the upper row even after the lower steel heats up.
        r.top[0].a_mm = 20.0;
        let mesh = p.section().unwrap().mesh(0.025);
        let t: Vec<_> = mesh.nodes.iter().map(|p| 550.0 - 1000.0 * p[1]).collect();
        for m in [None, Some(0.0)] {
            p.actions.as_mut().unwrap().m_ed_fi_knm = m;
            let method = Shear::new(&p, &mesh).unwrap();
            let trace = method.trace(1, &t).unwrap();
            assert_eq!(trace.point.resistance_n, None);
            assert_eq!(trace.directions[0].outcome, Outcome::NegativeCover);
            assert!(trace.directions[1].resistance_n.is_some());
            let series = method.series(&[vec![20.0; t.len()], t.clone()]).unwrap();
            assert_eq!(
                series.failure,
                Some(FailureTime::Indeterminate {
                    first_unknown_min: 1
                })
            );
        }
        p.actions.as_mut().unwrap().m_ed_fi_knm = Some(-1.0);
        let trace = Shear::new(&p, &mesh).unwrap().trace(1, &t).unwrap();
        assert_eq!(trace.point.governing, Some(Bending::Hogging));
        check(
            input(step(&trace.directions[0], "leg_contribution"), "p_y_m"),
            0.45,
        );
    }

    #[test]
    fn truss_limit_and_web_width_for_flanged_sections_and_slabs() {
        let mut p = beam();
        let links = p.reinforcement.as_mut().unwrap().stirrups.as_mut().unwrap();
        links.theta_deg = 30.0;
        links.spacing_mm = 25.0;
        links.diameter_mm = 18.0;
        for (shape, width) in [
            (
                Shape::Tee {
                    bf: 600.0,
                    hf: 100.0,
                    bw: 200.0,
                    h: 500.0,
                },
                0.2,
            ),
            (
                Shape::IBeam {
                    bft: 600.0,
                    hft: 100.0,
                    bw: 200.0,
                    bfb: 400.0,
                    hfb: 100.0,
                    h: 500.0,
                },
                0.2,
            ),
            (Shape::Slab { h: 500.0 }, 1.0),
        ] {
            p.section = shape;
            let mesh = p.section().unwrap().mesh(0.025);
            let trace = Shear::new(&p, &mesh)
                .unwrap()
                .trace(0, &vec![20.0; mesh.nodes.len()])
                .unwrap();
            let dir = &trace.directions[0];
            assert_eq!(dir.outcome, Outcome::Strut);
            check(input(step(dir, "v_rd_max"), "web_width_m"), width);
            check(input(step(dir, "v_rd_c"), "tension_width_m"), width);
            check(
                dir.resistance_n.unwrap(),
                width * 0.414 * 0.528 * 30e6 * 3.0_f64.sqrt() / 4.0,
            );
        }
    }

    #[test]
    fn cooled_legs_recover_only_when_hot_rolled() {
        // k_s on curve 3 is 0.70 at 400 °C. Hot-rolled steel returns to the cold force.
        for (steel, ks, temperature) in [
            (SteelType::HotRolled, 1.0, 20.0),
            (SteelType::ColdWorked, 0.70, 400.0),
        ] {
            let mut project = beam();
            project.fire = parametric_fire();
            project.duration_min = 2;
            project.materials = Some(Materials {
                steel,
                ..Materials::default()
            });
            let mesh = project.section().unwrap().mesh(0.025);
            let shear = Shear::new(&project, &mesh).unwrap();
            let [cold, hot] = [20.0, 400.0].map(|t| vec![t; mesh.nodes.len()]);
            assert_eq!(
                shear.point(0, &cold).unwrap_err(),
                InputError::MissingHistory
            );
            assert_eq!(
                shear.trace(0, &cold).unwrap_err(),
                InputError::MissingHistory
            );
            let mut history = ThermalHistory::new(project.fire);
            history.advance(&cold);
            history.advance(&hot);
            let trace = shear.trace(2, history.advance(&cold)).unwrap();
            let legs: Vec<_> = trace.directions[0]
                .steps
                .iter()
                .filter(|s| s.quantity == "leg_contribution")
                .collect();
            assert_eq!(legs.len(), 2);
            for leg in legs {
                check(leg.value, 69366.36579126262 * ks);
                check(input(leg, "temperature_c"), temperature);
            }
            let series = shear.series(&[&cold, &hot, &cold]).unwrap();
            assert_eq!(trace.point.resistance_n, series.points[2].resistance_n);
        }
    }
}
