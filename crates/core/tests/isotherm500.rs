//! Thermal integration for bending and shear using the 500 °C isotherm.

use calcina_core::mechanics::Bending;
use calcina_core::mechanics::isotherm500::Isotherm500;
use calcina_core::mechanics::shear::Shear;
use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::thermal2d::solve;

fn check_simulated_series(json: &str, width: f64) {
    let project = Project::from_json(json).unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.012);
    let minutes = project.duration_min as usize;
    let per_minute = (60.0 / DT) as usize;
    // The thermal observer starts after the first time step.
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries(),
        DT,
        minutes * per_minute,
        |step, field| {
            if step.is_multiple_of(per_minute) {
                frames.push(field.to_vec());
            }
        },
    )
    .unwrap();

    let analysis = Isotherm500::new(&project, &mesh).unwrap();
    let shear = Shear::new(&project, &mesh).unwrap();
    let curve = shear.series(&frames).unwrap();
    let trace = shear.trace(minutes, &frames[minutes]).unwrap();
    let initial = curve.points[0].resistance_n.unwrap();
    let final_value = curve.points[minutes].resistance_n.unwrap();
    assert!(final_value > 0.0 && final_value < initial);
    assert!((trace.point.resistance_n.unwrap() - final_value).abs() < 1e-8);
    assert_eq!(trace.directions.len(), 1);
    assert_eq!(
        trace.directions[0]
            .steps
            .iter()
            .filter(|s| s.quantity == "leg_contribution")
            .count(),
        2
    );
    let series = analysis.series(&frames).unwrap();
    assert_eq!(series.points.len(), minutes + 1);
    assert!((series.reference_width - width).abs() < 1e-12);
    let first = &series.points[0];
    let last = &series.points[minutes];
    assert_eq!(last.minute, minutes);
    let cold = first.sagging.moment().unwrap();
    let hot = last.sagging.moment().unwrap();
    assert!(cold > hot && hot > 0.0, "cold {cold}, hot {hot}");
    assert!(last.hogging.moment().unwrap() < 0.0);

    let sagging = analysis
        .trace(minutes, &frames[minutes], Bending::Sagging)
        .unwrap();
    let hogging = analysis
        .trace(minutes, &frames[minutes], Bending::Hogging)
        .unwrap();
    assert!((sagging.resistance.moment().unwrap() - hot).abs() < 1e-8);
    assert!((hogging.resistance.moment().unwrap() - last.hogging.moment().unwrap()).abs() < 1e-8);
    let last_field = &frames[minutes];
    let bar = project.longitudinal_bars().unwrap().next().unwrap();
    let expected_temperature = mesh
        .interpolate(last_field, bar.thermal_xy[0], bar.thermal_xy[1])
        .unwrap();
    let recorded_temperature = sagging
        .steps
        .iter()
        .find(|step| step.quantity == "bar_temperature")
        .unwrap();
    assert!((recorded_temperature.value - expected_temperature).abs() < 1e-8);
    assert!(recorded_temperature.value > T_INITIAL + 100.0);
    let retained = sagging
        .steps
        .iter()
        .find(|step| step.quantity == "retained_concrete_area")
        .unwrap();
    let gross: f64 = (0..mesh.triangles.len()).map(|i| mesh.signed_area(i)).sum();
    assert!(retained.value > 0.0 && retained.value < gross);

    // Check an externally consumable trace with stable keys and numeric inputs.
    let json = serde_json::to_value(&sagging).unwrap();
    assert_eq!(json["resistance"]["status"], "calculated");
    assert!(json["steps"].as_array().unwrap().iter().any(|step| {
        step["clause"] == "ec2_1_2.figure_4_2a"
            && step["quantity"] == "steel_strength_factor"
            && step["value"].is_number()
            && step["inputs"].is_array()
    }));
}

#[test]
fn annex_a_beam_thermal_frames_feed_both_bending_directions() {
    check_simulated_series(
        r#"{
        "version":2,"section":{"rect":{"b":300,"h":600}},"fire":"iso834","duration_min":60,
        "reinforcement":{"bottom":[{"n":3,"diameter_mm":20,"a_mm":45}],
                         "top":[{"n":2,"diameter_mm":16,"a_mm":35}],
                         "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":18}},
        "actions":{"m_ed_fi_knm":50}
    }"#,
        0.3,
    );
}

#[test]
fn tee_thermal_frames_feed_both_bending_directions() {
    check_simulated_series(
        r#"{
        "version":2,"section":{"tee":{"bf":480,"hf":160,"bw":160,"h":480}},"fire":"iso834","duration_min":60,
        "reinforcement":{"bottom":[{"n":2,"diameter_mm":16,"a_mm":35}],
                         "top":[{"n":3,"diameter_mm":16,"a_mm":35}],
                         "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":18}},
        "actions":{"m_ed_fi_knm":-60}
    }"#,
        0.16,
    );
}

#[test]
fn adiabatic_slab_retains_constant_width_through_hot_compression_face() {
    let project = Project::from_json(
        r#"{
        "version":2,"section":{"slab":{"h":200}},"fire":"iso834","duration_min":60,
        "reinforcement":{"top":[{"n":3,"diameter_mm":16,"a_mm":35}]}
    }"#,
    )
    .unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.01);
    let steps = project.duration_min as usize * (60.0 / DT) as usize;
    let field = solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries(),
        DT,
        steps,
        |_, _| {},
    )
    .unwrap();
    let analysis = Isotherm500::new(&project, &mesh).unwrap();
    let trace = analysis.trace(60, &field.t, Bending::Hogging).unwrap();
    assert!(trace.resistance.moment().unwrap() < 0.0);
    let factor = trace
        .steps
        .iter()
        .find(|step| step.quantity == "concrete_narrowing_factor")
        .unwrap();
    assert_eq!(factor.value, 1.0, "{factor:?}");
}
