//! Flexural resistance by the generalized zone method, based on EN 1992-1-2:2004 Annex B.2.
//!
//! The one-sided slab uses the equivalent-wall profile directly. For beams,
//! each fire-exposed edge gets its own profile and setback. Temperatures come
//! from the two-dimensional field, but a midpoint profile does not follow
//! changes in temperature along the edge near a re-entrant corner.

use crate::{
    mesh::Mesh,
    project::{Fire, Project},
};

use super::{
    Bending, Field,
    flexure::{Flexure, Method},
};

pub use super::flexure::{
    BendingTrace, DemandCheck, FailureTime, InputError, Resistance, ResistancePoint,
    ResistanceSeries, TraceInput, TraceStep,
};

/// Prepared calculation for a project and its thermal mesh.
pub struct ZoneMethod<'mesh>(Flexure<'mesh>);

impl<'mesh> ZoneMethod<'mesh> {
    /// Validates inputs and caches the thermal sample locations.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        // EN 1992-1-2:2004 §4.2.1 Note 1 limits Annex B.2 to standard fires.
        if matches!(project.fire, Fire::Parametric(_)) {
            return Err(InputError::ZonesStandardFireOnly);
        }
        Flexure::new(project, mesh, Method::Zones).map(Self)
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
    use crate::mechanics::isotherm500::Isotherm500;
    use crate::section::Exposure;

    fn slab() -> Project {
        Project::from_json(
            r#"{
            "version":2,"section":{"slab":{"h":200}},"fire":"iso834","duration_min":1,
            "reinforcement":{"top":[{"n":3,"diameter_mm":16,"a_mm":35}]}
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
            .find(|item| item.quantity == key)
            .unwrap()
            .value
    }

    fn close(actual: f64, expected: f64, absolute: f64) {
        assert!(
            (actual - expected).abs() <= absolute,
            "{actual} vs {expected}"
        );
    }

    #[test]
    fn one_sided_slab_matches_literal_b11_b12_and_hand_moment() {
        // Measured relative moment error: 9.89e-11.
        let project = slab();
        let mesh = project.section().unwrap().mesh(0.021);
        // Fire below. The midpoint temperatures from bottom to top are
        // 580, 540, ..., 220 °C; reference M is at the top face, at 200 °C.
        let t: Vec<_> = mesh.nodes.iter().map(|p| 600.0 - 2000.0 * p[1]).collect();
        let trace = ZoneMethod::new(&project, &mesh)
            .unwrap()
            .trace(1, &t, Bending::Hogging)
            .unwrap();
        let factors = [0.48, 0.54, 0.60, 0.66, 0.72, 0.77, 0.81, 0.85, 0.89, 0.93];
        let mean = 0.98 * factors.iter().sum::<f64>() / 10.0;
        let a_z = 0.2 * (1.0 - mean / 0.95);
        let tension = 3.0 * PI * 0.008_f64.powi(2) * 500e6;
        let block_depth = tension / (30e6 * 0.95);
        let expected = -tension * (0.165 - a_z - block_depth / 2.0);
        let got = trace.resistance.moment().unwrap();
        eprintln!(
            "one-sided slab: relative moment error {:.4e}",
            ((got - expected) / expected).abs()
        );
        close(got, expected, 1e-6 * expected.abs());
        close(step(&trace, "zone_profile_width").value, 0.2, 1e-12);
        close(step(&trace, "zone_mean_concrete_factor").value, mean, 1e-12);
        close(
            step(&trace, "zone_reference_concrete_factor").value,
            0.95,
            1e-12,
        );
        close(step(&trace, "zone_applied_setback").value, a_z, 1e-12);
        close(
            step(&trace, "retained_concrete_area").value,
            0.2 - a_z,
            1e-12,
        );
        assert_eq!(step(&trace, "independent_edge_profiles").value, 0.0);
        for (i, factor) in trace
            .steps
            .iter()
            .filter(|s| s.quantity == "zone_concrete_factor")
            .enumerate()
        {
            close(factor.value, factors[i], 1e-12);
            close(
                input(factor, "temperature_c"),
                580.0 - 40.0 * i as f64,
                1e-9,
            );
        }
        assert!(!trace.steps.iter().any(|s| s.clause == "ec2_1_2.table_b_1"));
    }

    #[test]
    fn uniform_initial_field_applies_zero_setback_and_matches_isotherm() {
        let project = slab();
        let mesh = project.section().unwrap().mesh(0.019);
        let t = vec![20.0; mesh.nodes.len()];
        let zones = ZoneMethod::new(&project, &mesh)
            .unwrap()
            .trace(0, &t, Bending::Hogging)
            .unwrap();
        let isotherm = Isotherm500::new(&project, &mesh)
            .unwrap()
            .trace(0, &t, Bending::Hogging)
            .unwrap();
        close(step(&zones, "zone_raw_setback").value, 0.004, 1e-12);
        assert_eq!(step(&zones, "zone_applied_setback").value, 0.0);
        assert_eq!(step(&zones, "unheated_20c_exception").value, 1.0);
        close(
            zones.resistance.moment().unwrap(),
            isotherm.resistance.moment().unwrap(),
            1e-8,
        );
    }

    #[test]
    fn opposed_fire_faces_use_half_thickness_and_keep_independent_setbacks() {
        let mut project = slab();
        project.exposure = Some(vec![
            Exposure::Fire,
            Exposure::Adiabatic,
            Exposure::Fire,
            Exposure::Adiabatic,
        ]);
        let mesh = project.section().unwrap().mesh(0.021);
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| {
                if p[1] < 0.1 {
                    600.0 - 3500.0 * p[1]
                } else {
                    250.0 + 1500.0 * (p[1] - 0.1)
                }
            })
            .collect();
        let trace = ZoneMethod::new(&project, &mesh)
            .unwrap()
            .trace(1, &t, Bending::Hogging)
            .unwrap();
        let widths: Vec<_> = trace
            .steps
            .iter()
            .filter(|s| s.quantity == "zone_profile_width")
            .collect();
        assert_eq!(widths.len(), 2);
        for entry in widths {
            close(entry.value, 0.1, 1e-12);
            assert_eq!(input(entry, "opposite_fire"), 1.0);
        }
        let setbacks: Vec<_> = trace
            .steps
            .iter()
            .filter(|s| s.quantity == "zone_applied_setback")
            .collect();
        assert!(setbacks[0].value > setbacks[1].value);
    }

    #[test]
    fn hotter_reference_clamps_negative_setback_and_zero_reference_is_traced() {
        let project = slab();
        let mesh = project.section().unwrap().mesh(0.02);
        let method = ZoneMethod::new(&project, &mesh).unwrap();
        let t: Vec<_> = mesh.nodes.iter().map(|p| 200.0 + 2500.0 * p[1]).collect();
        let trace = method.trace(1, &t, Bending::Hogging).unwrap();
        assert!(step(&trace, "zone_raw_setback").value < 0.0);
        assert_eq!(step(&trace, "zone_applied_setback").value, 0.0);
        close(step(&trace, "concrete_block_stress").value, 9.0e6, 1e-6);
        let t = vec![1200.0; mesh.nodes.len()];
        let trace = method.trace(1, &t, Bending::Hogging).unwrap();
        assert_eq!(trace.resistance, Resistance::NoEffectiveConcrete);
        assert_eq!(trace.resistance.moment(), Some(0.0));
        assert_eq!(step(&trace, "zone_setback_defined").value, 0.0);
        assert_eq!(
            input(step(&trace, "governing_concrete_factor"), "edge"),
            0.0
        );
        assert!(!trace.steps.iter().any(|s| s.quantity == "zone_raw_setback"));
    }

    #[test]
    fn slab_with_heat_exchange_on_a_lateral_face_is_inapplicable() {
        let mut project = slab();
        project.exposure = Some(vec![
            Exposure::Fire,
            Exposure::Ambient,
            Exposure::Ambient,
            Exposure::Adiabatic,
        ]);
        let mesh = project.section().unwrap().mesh(0.021);
        let trace = ZoneMethod::new(&project, &mesh)
            .unwrap()
            .trace(1, &vec![20.0; mesh.nodes.len()], Bending::Hogging)
            .unwrap();
        assert_eq!(trace.resistance, Resistance::SlabLateralExposure);
        assert_eq!(
            step(&trace, "slab_adiabatic_laterals").clause,
            "ec2_1_2.b_2"
        );
    }

    #[test]
    fn narrowing_multiplies_the_zone_reduced_strength_in_a_tee() {
        let project = Project::from_json(
            r#"{
            "version":2,"section":{"tee":{"bf":500,"hf":450,"bw":220,"h":500}},
            "fire":"iso834","duration_min":1,
            "reinforcement":{"top":[{"n":5,"diameter_mm":25,"a_mm":40}]}
        }"#,
        )
        .unwrap();
        let mesh = project.section().unwrap().mesh(0.022);
        let trace = ZoneMethod::new(&project, &mesh)
            .unwrap()
            .trace(1, &vec![300.0; mesh.nodes.len()], Bending::Hogging)
            .unwrap();
        assert!(trace.resistance.moment().unwrap() < 0.0);
        assert_eq!(step(&trace, "reentrant_midpoint_profile_limit").value, 1.0);
        assert_eq!(step(&trace, "independent_edge_profiles").value, 1.0);
        close(step(&trace, "governing_concrete_factor").value, 0.85, 1e-12);
        assert_eq!(step(&trace, "concrete_narrowing_factor").value, 0.9);
        close(
            step(&trace, "concrete_block_stress").value,
            30e6 * 0.85 * 0.9,
            1e-6,
        );
    }
}
