//! Nominal GFRP and hybrid flexure on the EC2 500 °C reduced section.
//!
//! The fire combination, hybrids and the variable block below crushing are
//! Calcina modelling assumptions. See `docs/validation/frp/README.md`.

use super::{
    Bending, CompressionBlock, Direction, Field, Flexure, Frame, Mesh, Method, Project, Shape,
    ThermalBar,
};
use crate::mechanics::{Equilibrium, LimitState};
use crate::reinforcement::ReinforcementMaterial;
use crate::standards::aci_440_11::{ULTIMATE_STRAIN, WHITNEY_FACTOR, balanced_depth, beta_one};
use crate::standards::frp::FrpModel;
use std::f64::consts::PI;

pub use super::{
    BendingTrace, DemandCheck, FailureTime, InputError, Resistance, ResistancePoint,
    ResistanceSeries, TraceInput, TraceStep,
};

/// Prepared flexure calculation for a project with longitudinal GFRP.
pub struct AciFlexure<'mesh>(pub(super) Flexure<'mesh>);

impl<'mesh> AciFlexure<'mesh> {
    /// Validate the section and cache the interpolation weights for each bar.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let beta = beta_one(project.materials.unwrap_or_default().f_ck_mpa)
            .ok_or(InputError::AciConcreteStrength)?;
        let longitudinal_gfrp = project.reinforcement.as_ref().is_some_and(|layout| {
            layout
                .bottom
                .iter()
                .chain(&layout.top)
                .any(|row| matches!(row.material, ReinforcementMaterial::Gfrp { .. }))
        });
        if !longitudinal_gfrp {
            return Err(InputError::MissingLongitudinalGfrp);
        }
        let rectangular = matches!(project.section, Shape::Rect { .. } | Shape::Slab { .. });
        Flexure::new(project, mesh, Method::Aci { beta, rectangular }).map(Self)
    }

    /// Compute both signed nominal moments [N·m] for one minute of nodal temperatures [°C].
    pub fn point<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<ResistancePoint, InputError> {
        self.0.point(minute, t.into())
    }

    /// Evaluate each minute and interpolate first failure for the signed action.
    pub fn series(&self, frames: &[impl AsRef<[f64]>]) -> Result<ResistanceSeries, InputError> {
        self.0.series(frames)
    }

    /// Trace one direction and minute [min] from its nodal temperatures [°C].
    pub fn trace<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
        bending: Bending,
    ) -> Result<BendingTrace, InputError> {
        self.0.trace(minute, t.into(), bending)
    }
}

/// End of the parabolic branch [–], EN 1992-1-1:2004 Table 3.1, f_ck ≤ 50 MPa.
const PEAK_STRAIN: f64 = 0.002;

// For relative depth z in [0,1], integrate 1 − max(1 − r(1 − z), 0)².
// Return the equivalent stress and depth ratios matching force and centroid.
fn parabolic_factors(strain: f64) -> (f64, f64) {
    let r = strain / PEAK_STRAIN;
    let (mean, beta) = if r <= 1.0 {
        (r * (1.0 - r / 3.0), (4.0 - r) / (6.0 - 2.0 * r))
    } else {
        let mean = 1.0 - 1.0 / (3.0 * r);
        let twice_first = 1.0 - 2.0 / (3.0 * r) + 1.0 / (6.0 * r * r);
        (mean, twice_first / mean)
    };
    (mean / beta, beta)
}

// Scale both factors to meet the Whitney block continuously at crushing.
// This extension is specific to Calcina, including its use on nonuniform widths.
pub(super) fn block(strength: f64, beta: f64, strain: f64) -> CompressionBlock {
    let mut block = CompressionBlock {
        stress: WHITNEY_FACTOR * strength,
        depth_factor: beta,
    };
    if strain < ULTIMATE_STRAIN {
        let (alpha, depth) = parabolic_factors(strain);
        let (alpha_u, depth_u) = parabolic_factors(ULTIMATE_STRAIN);
        block.stress *= alpha / alpha_u;
        block.depth_factor *= depth / depth_u;
    }
    block
}

const WHITNEY: &str = "aci_440_11.22_2_2_4_1";
const VARIABLE_BLOCK: &str = "calcina.normalized_parabola_rectangle";
const FIRE: &str = "calcina.gfrp_fire";

pub(super) fn concrete_steps(
    steps: &mut Vec<TraceStep>,
    method: &Flexure<'_>,
    frame: &Frame,
    calculation: &Direction,
    bending: Bending,
    beta: f64,
) -> &'static str {
    use TraceStep as S;
    let strength = method.materials.f_ck_mpa * 1e6;
    let hybrid = frame.bars.iter().any(|bar| bar.tension_factor.is_some());
    steps.extend([
        S::new(FIRE, "fire_strength_factor", 1.0, "").with("hybrid", f64::from(hybrid)),
        S::new(FIRE, "concrete_cylinder_strength", strength, "Pa").with("f_ck_pa", strength),
        S::new(
            "aci_440_11.22_2_2_1",
            "ultimate_concrete_strain",
            ULTIMATE_STRAIN,
            "",
        ),
        S::new(WHITNEY, "whitney_stress_factor", WHITNEY_FACTOR, ""),
        S::new("aci_440_11.table_22_2_2_4_3", "whitney_beta_one", beta, "")
            .with("f_c_pa", strength),
        S::new(
            "aci_440_11.22_2_3_3",
            "additional_gfrp_compression_force",
            0.0,
            "N",
        ),
    ]);
    let Ok(eq) = &calculation.result else {
        if calculation.no_tension {
            steps.push(S::new(FIRE, "active_tension_bars", 0.0, ""));
        }
        return WHITNEY;
    };
    let strain = eq.concrete.strain;
    let block = eq.concrete.block;
    let clause = if eq.limit_state == LimitState::GfrpRupture {
        steps.push(S::new(
            "ec2_1_1.table_3_1",
            "parabola_peak_strain",
            PEAK_STRAIN,
            "",
        ));
        let (alpha, depth) = parabolic_factors(strain);
        let (alpha_u, depth_u) = parabolic_factors(ULTIMATE_STRAIN);
        steps.extend([
            S::new(VARIABLE_BLOCK, "stress_scale", alpha / alpha_u, "")
                .with("alpha", alpha)
                .with("alpha_at_crushing", alpha_u),
            S::new(VARIABLE_BLOCK, "depth_scale", depth / depth_u, "")
                .with("beta", depth)
                .with("beta_at_crushing", depth_u),
        ]);
        if frame.uncut_rectangle {
            rectangular_bound(steps, method, frame, eq, bending, beta);
        }
        VARIABLE_BLOCK
    } else {
        WHITNEY
    };
    steps.extend([
        S::new("aci_440_11.22_2_1_2", "extreme_concrete_strain", strain, ""),
        S::new(clause, "concrete_block_stress", block.stress, "Pa")
            .with("f_c_pa", strength)
            .with("stress_factor", block.stress / strength),
        S::new(clause, "block_depth_factor", block.depth_factor, "")
            .with("concrete_strain", strain),
    ]);
    clause
}

// R22.3.1.1(a)–(b) is a separate comparison. Restrict it to a single
// homogeneous GFRP layer in an intact rectangle or one-metre slab strip.
fn rectangular_bound(
    steps: &mut Vec<TraceStep>,
    method: &Flexure<'_>,
    frame: &Frame,
    eq: &Equilibrium,
    bending: Bending,
    beta: f64,
) {
    let first = &method.bars[0].geometry;
    let same_factor = |a: f64, b: f64| a > 0.0 && b > 0.0 && (a - b).abs() <= 1e-12 * a.max(b);
    let same_layer = method.bars.iter().zip(&frame.bars).all(|(bar, t)| {
        bar.geometry.xy[1] == first.xy[1]
            && bar.geometry.material == first.material
            && same_factor(t.base_factor, frame.bars[0].base_factor)
            && same_factor(t.modulus_factor, frame.bars[0].modulus_factor)
    });
    if !same_layer {
        return;
    }
    let ReinforcementMaterial::Gfrp {
        f_fu_mpa, e_f_mpa, ..
    } = first.material
    else {
        return;
    };
    let area: f64 = method
        .bars
        .iter()
        .map(|bar| PI * (bar.geometry.diameter / 2.0).powi(2))
        .sum();
    let depth = (first.xy[1] - eq.compression_y).abs();
    let strength = f_fu_mpa * 1e6 * frame.bars[0].base_factor;
    let rupture = strength / (e_f_mpa * 1e6 * frame.bars[0].modulus_factor);
    let balanced = balanced_depth(depth, rupture);
    let sign = if bending == Bending::Sagging {
        1.0
    } else {
        -1.0
    };
    let bound = sign * area * strength * (depth - beta * balanced / 2.0);
    steps.extend([
        TraceStep::new("aci_440_11.r22_3_1_1b", "balanced_depth", balanced, "m")
            .with("effective_depth_m", depth)
            .with("rupture_strain", rupture),
        TraceStep::new("aci_440_11.r22_3_1_1a", "rupture_lower_bound", bound, "N·m")
            .with("area_m2", area)
            .with("f_fu_pa", strength)
            .with("effective_depth_m", depth)
            .with("beta_one", beta)
            .with("balanced_depth_m", balanced),
    ]);
}

pub(super) fn gfrp_steps(
    steps: &mut Vec<TraceStep>,
    bar: f64,
    thermal: &ThermalBar,
    model: FrpModel,
    f_fu_mpa: f64,
    e_f_mpa: f64,
) {
    use TraceStep as S;
    let clause = match model {
        FrpModel::Bisby => "calcina.frp.bisby",
        FrpModel::Saafi => "calcina.frp.saafi",
    };
    let strength = f_fu_mpa * 1e6 * thermal.base_factor;
    let modulus = e_f_mpa * 1e6 * thermal.modulus_factor;
    steps.extend([
        S::new(clause, "gfrp_strength_factor", thermal.base_factor, "")
            .with("bar", bar)
            .with("temperature_c", thermal.temperature),
        S::new(clause, "gfrp_modulus_factor", thermal.modulus_factor, "")
            .with("bar", bar)
            .with("temperature_c", thermal.temperature),
        S::new(clause, "reduced_gfrp_tensile_strength", strength, "Pa")
            .with("bar", bar)
            .with("design_f_fu_pa", f_fu_mpa * 1e6),
        S::new(clause, "reduced_gfrp_modulus", modulus, "Pa")
            .with("bar", bar)
            .with("e_f_pa", e_f_mpa * 1e6),
    ]);
    if modulus > 0.0 && strength > 0.0 {
        steps.push(
            S::new(
                "aci_440_11.r22_3_1_1",
                "gfrp_rupture_strain",
                strength / modulus,
                "",
            )
            .with("bar", bar),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::history::parametric_fire;
    use crate::mechanics::isotherm500::Isotherm500;
    use crate::reinforcement::Actions;
    use crate::section::Exposure;

    fn beam() -> Project {
        Project::from_json(
            r#"{
            "version":3,"section":{"rect":{"b":300,"h":500}},"fire":"astm_e119","duration_min":2,
            "materials":{"f_ck_mpa":35},
            "reinforcement":{"bottom":[{"n":2,"diameter_mm":16,"a_mm":40,
                "material":{"type":"gfrp","f_fu_mpa":800,"e_f_mpa":50000,"model":"saafi"}}]}
        }"#,
        )
        .unwrap()
    }

    fn step<'a>(trace: &'a BendingTrace, name: &str) -> &'a TraceStep {
        trace
            .steps
            .iter()
            .find(|step| step.quantity == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    }

    fn absent(trace: &BendingTrace, name: &str) {
        assert!(
            trace.steps.iter().all(|step| step.quantity != name),
            "unexpected {name}"
        );
    }

    fn trace_at(project: &Project, temperature: f64, bending: Bending) -> BendingTrace {
        let mesh = project.section().unwrap().mesh(0.027);
        AciFlexure::new(project, &mesh)
            .unwrap()
            .trace(0, &vec![temperature; mesh.nodes.len()], bending)
            .unwrap()
    }

    fn check_moment(trace: &BendingTrace, expected: f64) {
        let got = trace.resistance.moment().unwrap();
        let error = (got / expected - 1.0).abs();
        eprintln!("M = {got} N·m vs {expected}, relative error {error:.5e}");
        // Peak relative error 1.308e-9 for the four-bar Whitney benchmark.
        assert!(error < 1.64e-9);
        assert!((step(trace, "bending_resistance").value - got).abs() < 1e-8);
    }

    #[test]
    fn normalized_block_is_continuous_at_peak_and_crushing() {
        // At r = 1 the mean is 2/3 and the centroid is at 3c/8.
        // At r = 1.5 these are 7/9 and 17c/42, respectively.
        for (strain, alpha, beta) in [(0.002, 8.0 / 9.0, 0.75), (0.003, 49.0 / 51.0, 17.0 / 21.0)] {
            let (a, b) = parabolic_factors(strain);
            assert!((a - alpha).abs() < 1e-14 && (b - beta).abs() < 1e-14);
            let left = block(35e6, 0.8, strain.next_down());
            let right = block(35e6, 0.8, strain.next_up().min(0.003));
            assert!((left.stress / right.stress - 1.0).abs() < 1e-14);
            assert!((left.depth_factor - right.depth_factor).abs() < 1e-14);
        }
        let ultimate = block(35e6, 0.8, 0.003);
        assert!((ultimate.stress - 29.75e6).abs() < 1e-8);
        assert!((ultimate.depth_factor - 0.8).abs() < 1e-14);
    }

    #[test]
    fn cold_crushing_matches_independent_whitney_quadratic_for_both_signs() {
        let mut project = beam();
        let row = &mut project.reinforcement.as_mut().unwrap().bottom[0];
        row.n = 4;
        row.diameter_mm = 20.0;
        // N, mm. At ε_cu solve K c² + L c − L d = 0 independently.
        let k = 0.85 * 35.0 * 300.0 * 0.8;
        let l = 4.0 * PI * 10.0_f64.powi(2) * 50_000.0 * 0.003;
        let c = ((l * l + 4.0 * k * l * 460.0).sqrt() - l) / (2.0 * k);
        let moment = k * c * (460.0 - 0.8 * c / 2.0) / 1000.0;
        for (bending, sign) in [(Bending::Sagging, 1.0), (Bending::Hogging, -1.0)] {
            let trace = trace_at(&project, 20.0, bending);
            assert_eq!(trace.limit_state, Some(LimitState::ConcreteCrushing));
            check_moment(&trace, sign * moment);
            assert!((step(&trace, "neutral_axis_depth").value * 1000.0 - c).abs() < 1e-6);
            assert_eq!(
                step(&trace, "whitney_beta_one").clause,
                "aci_440_11.table_22_2_2_4_3"
            );
            assert_eq!(step(&trace, "concrete_block_stress").clause, WHITNEY);
            absent(&trace, "rupture_lower_bound");
            absent(&trace, "steel_strength_factor");
            absent(&trace, "concrete_narrowing_factor");
            let rows = project.reinforcement.as_mut().unwrap();
            std::mem::swap(&mut rows.top, &mut rows.bottom);
        }
    }

    #[test]
    fn rupture_reports_equilibrium_and_separate_commentary_bound() {
        let trace = trace_at(&beam(), 20.0, Bending::Sagging);
        assert_eq!(trace.limit_state, Some(LimitState::GfrpRupture));
        // Reference integration by Simpson's rule on each branch, see validation report.
        check_moment(&trace, 141_755.850_128_252_44);
        let bound = step(&trace, "rupture_lower_bound");
        assert_eq!(bound.clause, "aci_440_11.r22_3_1_1a");
        assert!((bound.value / 138_635.375_279_660_34 - 1.0).abs() < 1e-14);
        assert!(bound.value < trace.resistance.moment().unwrap());
        assert_eq!(step(&trace, "block_depth_factor").clause, VARIABLE_BLOCK);
        assert!((step(&trace, "extreme_concrete_strain").value - 0.002041061121642).abs() < 1e-11);
        let y_min = trace
            .compression_contours_m
            .as_ref()
            .unwrap()
            .iter()
            .flatten()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        assert!((0.5 - y_min - step(&trace, "compression_block_depth").value).abs() < 1e-10);
        let json = serde_json::to_value(trace).unwrap();
        assert_eq!(json["limit_state"], "gfrp_rupture");
    }

    #[test]
    fn hot_face_moves_the_origin_and_excludes_the_rectangle_bound() {
        let project = beam();
        let mesh = project.section().unwrap().mesh(0.01);
        let method = AciFlexure::new(&project, &mesh).unwrap();
        // Top 50 mm lost, d = 410 mm, bars still at 20 °C.
        let field: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| (500.0 + 2000.0 * (p[1] - 0.45)).max(20.0))
            .collect();
        let trace = method.trace(1, &field, Bending::Sagging).unwrap();
        check_moment(&trace, 125_816.031_966_169_61);
        assert!((step(&trace, "retained_concrete_area").value - 0.135).abs() < 1e-12);
        absent(&trace, "rupture_lower_bound");
        let hot = method.point(2, &vec![501.0; mesh.nodes.len()]).unwrap();
        assert_eq!(hot.sagging, Resistance::NoConcrete);
    }

    #[test]
    fn rupture_bound_requires_one_uniform_gfrp_layer() {
        let mut project = beam();
        let mesh = project.section().unwrap().mesh(0.02);
        let method = AciFlexure::new(&project, &mesh).unwrap();
        // The rectangle is intact but the GFRP bars have different strengths.
        let field: Vec<_> = mesh.nodes.iter().map(|p| 20.0 + 100.0 * p[0]).collect();
        let trace = method.trace(0, &field, Bending::Sagging).unwrap();
        assert_eq!(trace.limit_state, Some(LimitState::GfrpRupture));
        absent(&trace, "rupture_lower_bound");
        let rows = &mut project.reinforcement.as_mut().unwrap().bottom;
        rows[0].n = 1;
        let mut second = rows[0];
        second.a_mm = 100.0;
        rows.push(second);
        let trace = trace_at(&project, 20.0, Bending::Sagging);
        assert_eq!(trace.limit_state, Some(LimitState::GfrpRupture));
        absent(&trace, "rupture_lower_bound");
    }

    #[test]
    fn saafi_jump_and_lost_reinforcement_preserve_first_failure() {
        let mut project = beam();
        project.actions = Some(Actions {
            m_ed_fi_knm: Some(-20.0),
            ..Default::default()
        });
        let rows = project.reinforcement.as_mut().unwrap();
        std::mem::swap(&mut rows.top, &mut rows.bottom);
        let mesh = project.section().unwrap().mesh(0.023);
        let method = AciFlexure::new(&project, &mesh).unwrap();
        let frames = [20.0, 300.0, 400.0].map(|t| vec![t; mesh.nodes.len()]);
        let series = method.series(&frames).unwrap();
        assert!(series.width_class_limit_min.is_none() && series.setbacks_m.is_none());
        let trace = method.trace(1, &frames[1], Bending::Hogging).unwrap();
        check_moment(&trace, -36_116.456_033_304_2);
        assert_eq!(series.points[1].hogging, trace.resistance);
        assert!((step(&trace, "gfrp_strength_factor").value - 0.25).abs() < 1e-14);
        assert!((step(&trace, "gfrp_modulus_factor").value - 0.5).abs() < 1e-14);
        let lost = method.trace(2, &frames[2], Bending::Hogging).unwrap();
        assert_eq!(lost.resistance, Resistance::NoTensionReinforcement);
        absent(&lost, "gfrp_rupture_strain");
        assert_eq!(lost.resistance.moment(), Some(0.0));
        let DemandCheck::Checked {
            bending: Bending::Hogging,
            failure: FailureTime::Failed { minute },
            class_r_min: None,
            ..
        } = series.demand
        else {
            panic!("unexpected check {:?}", series.demand);
        };
        assert!((minute - (2.0 - 20.0 / 36.1164560333042)).abs() < 1e-8);
        for (t, factor) in [(20.0, 1.0), (20.0_f64.next_up(), 0.95)] {
            let trace = method
                .trace(0, &vec![t; mesh.nodes.len()], Bending::Hogging)
                .unwrap();
            assert!(
                trace
                    .steps
                    .iter()
                    .filter(|s| s.quantity == "gfrp_strength_factor")
                    .all(|s| (s.value - factor).abs() < 1e-14)
            );
        }
    }

    #[test]
    fn hybrid_uses_ec2_steel_and_no_additional_gfrp_compression_force() {
        let project = Project::from_json(include_str!(
            "../../../../../docs/examples/hybrid-astm.json"
        ))
        .unwrap();
        let trace = trace_at(&project, 20.0, Bending::Sagging);
        check_moment(&trace, 216_897.580_379_598_1);
        assert_eq!(
            trace
                .steps
                .iter()
                .filter(|s| s.quantity == "steel_strength_factor")
                .count(),
            2
        );
        assert_eq!(
            trace
                .steps
                .iter()
                .filter(|s| s.quantity == "gfrp_strength_factor")
                .count(),
            3
        );
        absent(&trace, "rupture_lower_bound");
        let opposite = trace_at(&project, 20.0, Bending::Hogging);
        assert!(opposite.resistance.moment().unwrap() < 0.0);
        assert!(
            opposite
                .steps
                .iter()
                .filter(|s| s.quantity == "bar_force")
                .take(3)
                .all(|s| s.value <= 0.0)
        );
    }

    #[test]
    fn slab_uses_centreline_and_one_metre_with_adiabatic_sides() {
        let mut project = beam();
        project.section = Shape::Slab { h: 200.0 };
        let trace = trace_at(&project, 20.0, Bending::Sagging);
        check_moment(&trace, 49_531.454_406_650_475);
        assert!((step(&trace, "retained_concrete_area").value - 0.2).abs() < 1e-12);
        project.exposure = Some(vec![
            Exposure::Fire,
            Exposure::Ambient,
            Exposure::Ambient,
            Exposure::Adiabatic,
        ]);
        assert_eq!(
            trace_at(&project, 20.0, Bending::Sagging).resistance,
            Resistance::SlabLateralExposure
        );
    }

    #[test]
    fn aci_range_and_ec2_entry_points_stay_separate() {
        let mut project = beam();
        let mesh = project.section().unwrap().mesh(0.02);
        assert!(matches!(
            Isotherm500::new(&project, &mesh),
            Err(InputError::UnsupportedGfrp)
        ));
        project.materials.as_mut().unwrap().f_ck_mpa = 20.0;
        assert!(project.section().is_ok());
        assert!(matches!(
            AciFlexure::new(&project, &mesh),
            Err(InputError::AciConcreteStrength)
        ));
        project.materials.as_mut().unwrap().f_ck_mpa = 21.0;
        assert!(AciFlexure::new(&project, &mesh).is_ok());
        project.reinforcement.as_mut().unwrap().bottom[0].material =
            ReinforcementMaterial::Steel {};
        assert!(matches!(
            AciFlexure::new(&project, &mesh),
            Err(InputError::MissingLongitudinalGfrp)
        ));
        assert!(Isotherm500::new(&project, &mesh).is_ok());
    }

    #[test]
    fn cooled_gfrp_bars_keep_the_hot_resistance() {
        let mut project = beam();
        project.fire = parametric_fire();
        // Saafi is a total loss at 400 °C. Bisby leaves a nonzero moment.
        let ReinforcementMaterial::Gfrp { ref mut model, .. } =
            project.reinforcement.as_mut().unwrap().bottom[0].material
        else {
            unreachable!()
        };
        *model = FrpModel::Bisby;
        let mesh = project.section().unwrap().mesh(0.027);
        let [cold, hot] = [20.0, 400.0].map(|t| vec![t; mesh.nodes.len()]);
        let method = AciFlexure::new(&project, &mesh).unwrap();
        assert_eq!(
            method.point(0, &cold).unwrap_err(),
            InputError::MissingHistory
        );
        assert_eq!(
            method.trace(0, &cold, Bending::Sagging),
            Err(InputError::MissingHistory)
        );
        let series = method.series(&[&cold, &hot, &cold]).unwrap();
        let [m0, m1, m2] = [0, 1, 2].map(|i| series.points[i].sagging.moment().unwrap());
        assert!(0.0 < m1 && m1 < m0);
        assert_eq!(m2, m1);
    }
}
