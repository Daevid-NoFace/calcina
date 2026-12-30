//! Flexural resistance by the 500 °C isotherm method, EN 1992-1-2:2004 Annex B.1.

use crate::{mesh::Mesh, project::Project};

use super::{
    Bending, Field,
    flexure::{Flexure, Method},
};

pub use super::flexure::{
    BendingTrace, DemandCheck, FailureTime, InputError, Resistance, ResistancePoint,
    ResistanceSeries, TraceInput, TraceStep,
};

/// Prepared calculation for a project and its thermal mesh.
pub struct Isotherm500<'mesh>(Flexure<'mesh>);

impl<'mesh> Isotherm500<'mesh> {
    /// Validates inputs and caches the thermal sample locations.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        Flexure::new(project, mesh, Method::Isotherm500).map(Self)
    }

    /// Compute both bending directions at one minute [min] from nodal temperatures [°C].
    pub fn point<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<ResistancePoint, InputError> {
        self.0.point(minute, t.into())
    }

    /// Computes both directions for every minute from zero through the project duration.
    pub fn series(&self, frames: &[impl AsRef<[f64]>]) -> Result<ResistanceSeries, InputError> {
        self.0.series(frames)
    }

    /// Computes the trace for one minute and direction from its nodal temperatures [°C].
    pub fn trace<'a>(
        &self,
        minute: usize,
        temperature: impl Into<Field<'a>>,
        bending: Bending,
    ) -> Result<BendingTrace, InputError> {
        self.0.trace(minute, temperature.into(), bending)
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;
    use crate::{
        mechanics::{
            ThermalHistory, check::Mechanics, history::parametric_fire, zones::ZoneMethod,
        },
        project::{Fire, Shape},
        reinforcement::Materials,
        section::Exposure,
        standards::ec2_2004::SteelType,
    };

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

    #[test]
    fn only_the_iso_834_fire_gets_an_r_class() {
        let mut project = rectangle();
        project.duration_min = 60;
        project.actions = serde_json::from_str(r#"{"m_ed_fi_knm":60}"#).unwrap();
        let mesh = project.section().unwrap().mesh(0.04);
        let frames = vec![vec![20.0; mesh.nodes.len()]; 61];
        let run = |project: &Project| {
            let method = Isotherm500::new(project, &mesh).unwrap();
            let trace = method.trace(60, &frames[60], Bending::Sagging).unwrap();
            step(&trace, "reference_width");
            let classes: Vec<_> = trace
                .steps
                .iter()
                .filter(|s| s.quantity == "minimum_width")
                .map(|s| input(s, "class_min"))
                .collect();
            (method.series(&frames).unwrap(), classes)
        };
        let (iso, iso_classes) = run(&project);
        project.fire = Fire::AstmE119;
        let (astm, astm_classes) = run(&project);

        assert_eq!(iso_classes, [60.0, 90.0, 120.0, 180.0, 240.0]);
        assert!(astm_classes.is_empty());
        assert_eq!(iso.width_class_limit_min, Some(240));
        assert_eq!(astm.width_class_limit_min, None);
        assert_eq!(iso.points, astm.points);
        let checked = |demand| match demand {
            DemandCheck::Checked {
                failure,
                verified_through_min,
                class_r_min,
                numerical_threshold_min,
                verified_30_min,
                ..
            } => (
                (failure, verified_through_min, verified_30_min),
                (class_r_min, numerical_threshold_min),
            ),
            other => panic!("expected checked demand, got {other:?}"),
        };
        let (iso_times, iso_rating) = checked(iso.demand);
        let (astm_times, astm_rating) = checked(astm.demand);
        assert_eq!(iso_times, astm_times);
        assert_eq!(iso_rating, (Some(60), None));
        assert_eq!(astm_rating, (None, Some(60)));
    }

    fn cooling_project(steel: SteelType) -> Project {
        let mut project = rectangle();
        project.fire = parametric_fire();
        project.duration_min = 2;
        project.materials = Some(Materials {
            steel,
            ..Materials::default()
        });
        project
    }

    #[test]
    fn only_cold_worked_steel_keeps_its_hot_strength_after_cooling() {
        // Curve 1 keeps k_s = 1 up to 400 °C, so hot-rolled steel also needs 500 °C
        // (concrete still retained) to lose anything while hot.
        for (steel, peak, drops, recovers) in [
            (SteelType::HotRolled, 400.0, false, true),
            (SteelType::HotRolled, 500.0, true, true),
            (SteelType::ColdWorked, 400.0, true, false),
        ] {
            let project = cooling_project(steel);
            let mesh = project.section().unwrap().mesh(0.03);
            let [cold, hot] = [20.0, peak].map(|t| vec![t; mesh.nodes.len()]);
            let series = Isotherm500::new(&project, &mesh)
                .unwrap()
                .series(&[&cold, &hot, &cold])
                .unwrap();
            let [m0, m1, m2] = [0, 1, 2].map(|i| series.points[i].sagging.moment().unwrap());
            assert_eq!(m1 < m0, drops, "{steel:?} at {peak}");
            assert_eq!(m2, if recovers { m0 } else { m1 }, "{steel:?}");
            // R classes belong to ISO 834.
            assert_eq!(series.width_class_limit_min, None);
        }
    }

    #[test]
    fn removed_concrete_does_not_come_back_on_cooling() {
        let project = cooling_project(SteelType::HotRolled);
        let mesh = crate::mesh::Mesh::rectangle(0.3, 0.5, 60, 20);
        let cold = vec![20.0; mesh.nodes.len()];
        // 500 °C at 15 mm from the left face.
        let cut: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, _]| (650.0 - 10000.0 * x).max(20.0))
            .collect();
        let got = Isotherm500::new(&project, &mesh)
            .unwrap()
            .series(&[&cold, &cut, &cold])
            .unwrap()
            .points[2]
            .sagging
            .moment()
            .unwrap();
        let tension = 3.0 * PI * 0.008_f64.powi(2) * 500e6;
        let expected = tension * (0.46 - tension / (2.0 * 0.285 * 30e6));
        eprintln!("relative error {:.3e}", (got / expected - 1.0).abs());
        // Measured relative error 9.147e-11.
        close(got, expected, 1.15e-10 * expected);

        // The same cut from below a slab, on its centreline profile.
        let mut project = project;
        project.section = Shape::Slab { h: 500.0 };
        let mesh = crate::mesh::Mesh::rectangle(crate::section::SLAB_STRIP, 0.5, 2, 100);
        let cold = vec![20.0; mesh.nodes.len()];
        let cut: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[_, y]| (650.0 - 10000.0 * y).max(20.0))
            .collect();
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let mut history = ThermalHistory::new(project.fire);
        history.advance(&cold);
        history.advance(&cut);
        let trace = method
            .trace(2, history.advance(&cold), Bending::Sagging)
            .unwrap();
        close(step(&trace, "retained_concrete_area").value, 0.485, 1e-12);
    }

    #[test]
    fn trace_with_history_matches_the_series_at_every_minute() {
        let project = cooling_project(SteelType::ColdWorked);
        let mesh = project.section().unwrap().mesh(0.03);
        let frames = [20.0, 550.0, 100.0].map(|bottom| {
            mesh.nodes
                .iter()
                .map(|p| (bottom - 1000.0 * p[1]).max(20.0))
                .collect::<Vec<_>>()
        });
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let series = method.series(&frames).unwrap();
        let mut history = ThermalHistory::new(project.fire);
        for (minute, frame) in frames.iter().enumerate() {
            let trace = method
                .trace(minute, history.advance(frame), Bending::Sagging)
                .unwrap();
            assert_eq!(trace.resistance, series.points[minute].sagging);
        }
    }

    #[test]
    fn a_short_frame_under_a_parametric_fire_is_invalid() {
        let project = cooling_project(SteelType::HotRolled);
        let mesh = project.section().unwrap().mesh(0.04);
        let t = vec![20.0; mesh.nodes.len()];
        let method = Isotherm500::new(&project, &mesh).unwrap();
        for (frames, minute) in [([&t[1..], &t, &t], 0), ([&t, &t[1..], &t], 1)] {
            assert_eq!(
                method.series(&frames).unwrap_err(),
                InputError::InvalidFrame { minute }
            );
        }
    }

    #[test]
    fn parametric_fire_needs_history_and_has_no_zone_method() {
        let project = cooling_project(SteelType::HotRolled);
        let mesh = project.section().unwrap().mesh(0.04);
        let t = vec![20.0; mesh.nodes.len()];
        let method = Isotherm500::new(&project, &mesh).unwrap();
        for minute in [0, 1] {
            assert_eq!(
                method.point(minute, &t).unwrap_err(),
                InputError::MissingHistory
            );
            assert_eq!(
                method.trace(minute, &t, Bending::Sagging),
                Err(InputError::MissingHistory)
            );
        }
        assert!(matches!(
            ZoneMethod::new(&project, &mesh),
            Err(InputError::ZonesStandardFireOnly)
        ));
        let method = Mechanics::new(&project, &mesh).unwrap();
        let mut history = ThermalHistory::new(project.fire);
        let field = history.advance(&t);
        assert!(method.point(0, field).unwrap().1.is_none());
        let trace = method.trace(0, field).unwrap();
        assert!(trace.zones.is_none());
        assert_eq!(trace.zones_error, Some("zones_standard_fire_only"));
    }
}
