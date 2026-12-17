//! Comparison of the generalized zone and isotherm methods on the Annex A beam.

use calcina_core::mechanics::Bending;
use calcina_core::mechanics::isotherm500::Isotherm500;
use calcina_core::mechanics::zones::ZoneMethod;
use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::thermal2d::solve;

#[test]
fn annex_a_beam_bounds_difference_against_isotherm() {
    let project = Project::from_json(
        r#"{
        "version":2,"section":{"rect":{"b":300,"h":600}},"fire":"iso834","duration_min":120,
        "reinforcement":{"bottom":[{"n":3,"diameter_mm":20,"a_mm":45}],
                         "top":[{"n":3,"diameter_mm":20,"a_mm":45}]},
        "actions":{"m_ed_fi_knm":50}
    }"#,
    )
    .unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.012);
    let minutes = project.duration_min as usize;
    let per_minute = (60.0 / DT) as usize;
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

    let zone_method = ZoneMethod::new(&project, &mesh).unwrap();
    let zones = zone_method.series(&frames).unwrap();
    let iso = Isotherm500::new(&project, &mesh)
        .unwrap()
        .series(&frames)
        .unwrap();
    assert_eq!(zones.points.len(), minutes + 1);
    assert_eq!(iso.points.len(), minutes + 1);
    let cold = [
        iso.points[0].sagging.moment().unwrap(),
        iso.points[0].hogging.moment().unwrap(),
    ];
    assert!(cold[0] > 0.0 && cold[1] < 0.0);
    let mut worst = (0.0, 0, Bending::Sagging);
    for (z, i) in zones.points.iter().zip(&iso.points) {
        assert_eq!(z.minute, i.minute);
        for (a, b, cold, direction) in [
            (z.sagging, i.sagging, cold[0], Bending::Sagging),
            (z.hogging, i.hogging, cold[1], Bending::Hogging),
        ] {
            let percent = (a
                .moment()
                .unwrap_or_else(|| panic!("zones minute {} {direction:?}: {a:?}", z.minute))
                - b.moment().unwrap_or_else(|| {
                    panic!("isotherm minute {} {direction:?}: {b:?}", i.minute)
                }))
            .abs()
                / cold.abs();
            if i.minute == 0 {
                assert!(percent < 1e-9);
            }
            if percent > worst.0 {
                worst = (percent, z.minute, direction);
            }
        }
    }
    eprintln!(
        "maximum difference normalized by cold moment: {:.8} at minute {} {:?}",
        worst.0, worst.1, worst.2
    );
    // Measured maximum 0.17014607 at minute 120 in hogging. Allow 1.25 times that value.
    assert!(worst.0 < 0.2127, "{worst:?}");

    let trace = zone_method
        .trace(120, &frames[120], Bending::Sagging)
        .unwrap();
    let reference_steps: Vec<_> = trace
        .steps
        .iter()
        .filter(|s| s.quantity == "zone_reference_concrete_factor")
        .collect();
    assert_eq!(reference_steps.len(), 3); // bottom, right and left
    let min = reference_steps.iter().map(|s| s.value).fold(1.0, f64::min);
    let governing = trace
        .steps
        .iter()
        .find(|s| s.quantity == "governing_concrete_factor")
        .unwrap();
    assert!((min - governing.value).abs() < 1e-12);
    assert!(
        (trace.resistance.moment().unwrap() - zones.points[120].sagging.moment().unwrap()).abs()
            < 1e-8
    );
}
