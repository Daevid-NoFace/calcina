//! Coherence with EN 1992-1-2:2004 Table 5.5, column 5.
use calcina_core::mechanics::Bending;
use calcina_core::mechanics::isotherm500::{DemandCheck, FailureTime, Isotherm500};
use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::thermal2d::solve;
use serde_json::json;
use std::f64::consts::PI;

// (rating [min], width [mm], axis distance [mm], number of 16 mm bars).
type Beam = (usize, f64, f64, u32);
// Refined failure time [min], regression tolerance [min]. Differences from
// 10 mm / 30 s are 0.75973, 0.79663 and 0.12946 min, respectively.
const CASES: [(Beam, f64, f64); 3] = [
    ((60, 300., 25., 3), 51.007154, 0.95),
    ((90, 400., 35., 4), 88.441110, 1.00),
    ((120, 500., 50., 5), 155.553959, 0.162),
];

fn beam((_, b, a, _): Beam, n: u32, diameter: f64) -> (Project, f64, f64) {
    // Persistent ULS, EN 1992-1-1 Table 2.1N and §3.1.7. Use MPa and mm.
    let d = 500.0 - a;
    let fyd = 500.0 / 1.15;
    let force = f64::from(n) * PI * (diameter / 2.0).powi(2) * fyd;
    let x = force / (0.8 * b * (30.0 / 1.5));
    assert!(0.0035 * (d - x) / x > fyd / 200000.0);
    let cold = force * (d - 0.4 * x) / 1e6;
    let action = 0.7 * cold;
    let project = Project::from_json(
        &json!({
            "version":2, "section":{"rect":{"b":b,"h":500}}, "fire":"iso834","duration_min":180,
            "exposure":["fire","fire","ambient","fire"],
            "materials":{"f_ck_mpa":30,"f_yk_mpa":500,"aggregate":"siliceous","steel":"hot_rolled"},
            "reinforcement":{"bottom":[{"n":n,"diameter_mm":diameter,"a_mm":a}]},
            "actions":{"m_ed_fi_knm":action}
        })
        .to_string(),
    )
    .unwrap();
    (project, cold, action)
}

fn failures(case: Beam, cell: f64, dt: f64) -> [f64; 3] {
    let (r, _, _, count) = case;
    let (project, _, base_action) = beam(case, count, 16.0);
    let section = project.section().unwrap();

    let mesh = section.mesh(cell);
    let per_minute = (60.0 / dt) as usize;
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries(),
        dt,
        project.duration_min as usize * per_minute,
        |step, field| {
            if step.is_multiple_of(per_minute) {
                frames.push(field.to_vec());
            }
        },
    )
    .unwrap();
    // Reuse one temperature history per geometry. Bars do not enter the thermal solve.
    // Nearest whole number of Ø12 bars, then a theoretical exact-area control.
    let rounded = (f64::from(count) * 16.0_f64.powi(2) / 12.0_f64.powi(2)).round() as u32;
    let layouts = [
        (count, 16.0),
        (rounded, 12.0),
        (2 * count, 16.0 / 2.0_f64.sqrt()),
    ];
    let times = layouts.map(|(n, diameter)| {
        let area_ratio = f64::from(n) * diameter.powi(2) / (f64::from(count) * 16.0_f64.powi(2));
        assert!((area_ratio - 1.0).abs() <= 0.0625);
        let (project, cold, action) = beam(case, n, diameter);
        if n == 2 * count {
            assert!((area_ratio - 1.0).abs() < 1e-12);
            assert!((action - base_action).abs() < 1e-10);
        }
        println!("{n} bars Ø{diameter:.3} mm, steel area ratio {area_ratio:.5}");
        let method = Isotherm500::new(&project, &mesh).unwrap();
        let series = method.series(&frames).unwrap();
        let DemandCheck::Checked {
            failure: FailureTime::Failed { minute },
            ..
        } = series.demand
        else {
            panic!(
                "R{r}: expected a resolved crossing within 180 min, got {:?}",
                series.demand
            )
        };
        let capacity = series.points[r].sagging.moment().unwrap() / 1000.0;
        println!(
            "R{r}, cell={cell} m, dt={dt} s, failure={minute:.6} min, margin={:+.6} min, \
             cold={cold:.3}, action={action:.3}, capacity={capacity:.3} kN·m",
            minute - r as f64
        );
        let tr = method.trace(r, &frames[r], Bending::Sagging).unwrap();
        for key in ["bar_temperature", "steel_strength_factor", "bar_strain"] {
            let values: Vec<_> = tr
                .steps
                .iter()
                .filter(|s| s.quantity == key)
                .map(|s| s.value)
                .collect();
            assert_eq!(values.len(), n as usize);
            println!("{key} {values:?}");
        }
        assert_eq!(minute >= r as f64, capacity >= action);
        minute
    });
    let [original, phi12, equal_area] = times;
    // PYRO-28 uses the Ø12 row for the rating check on both meshes.
    // The original Ø16 row remains a regression case, including its shortfalls.
    assert!(
        phi12 >= r as f64,
        "{rounded}Ø12: R{r} missed at {phi12} min"
    );
    assert!(
        equal_area >= r as f64,
        "equal-area control missed R{r} at {equal_area} min"
    );
    for (layout, time) in [("Ø12", phi12), ("equal area", equal_area)] {
        assert!(
            time > original,
            "{layout}: no gain over {original} min at R{r}"
        );
    }
    times
}

#[test]
fn table_5_5_regression() {
    // Limit changes to ~1.25 times the difference on simultaneous h/2, dt/4
    // refinement. These numerical bounds do not certify the nominal ratings.
    // Ø12 and equal-area differences [min] on refinement, by rating:
    // (0.81422, 0.84041), (0.77460, 0.79225), (0.14087, 0.06305).
    let sensitivity = [
        [(62.306439, 1.02), (64.825718, 1.051)],
        [(102.740154, 0.97), (104.640409, 0.991)],
        [(171.975895, 0.177), (173.321800, 0.079)],
    ];
    for ((case, reference, limit), variants) in CASES.into_iter().zip(sensitivity) {
        let times = failures(case, 0.010, DT);
        let targets = [(reference, limit), variants[0], variants[1]];
        for (minute, (expected, tolerance)) in times.into_iter().zip(targets) {
            assert!(
                (minute - expected).abs() < tolerance,
                "R{}: {minute} vs {expected} min",
                case.0
            );
        }
        if case.0 == 120 {
            assert!(times[0] >= 120.0);
        }
    }
}

#[test]
#[ignore = "slow mesh and time refinement, run with --ignored --nocapture"]
fn table_5_5_refinement() {
    for (case, reference, _) in CASES {
        let minute = failures(case, 0.005, DT / 4.0)[0];
        assert!((minute - reference).abs() < 0.001);
    }
}
