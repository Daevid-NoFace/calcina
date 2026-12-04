//! Validation of the 2D thermal solver against EN 1992-1-2:2004 Annex A
//! (temperature profiles of a slab and a beam under ISO 834).
//!
//! Reference data: `docs/validation/ec2_annex_a/` (see its README).
//! Acceptance rule: |T_solver - T_ref| <= max(5 % of T_ref, 25 C) at every point.

use pyrosec_core::section::{DEFAULT_CONCRETE, DT, Exposure, RectSection, T_INITIAL};
use pyrosec_core::thermal2d::solve;

const SLAB_CSV: &str = include_str!("../../../docs/validation/ec2_annex_a/slab_200.csv");
const BEAM_CSV: &str = include_str!("../../../docs/validation/ec2_annex_a/beam_600x300.csv");

/// Comparison of one point.
struct Point {
    /// Time [min]
    time: usize,
    /// Position label, e.g. "x=130 y=300 [mm]"
    label: String,
    /// Reference temperature [C]
    reference: f64,
    /// Solver temperature [C]
    solver: f64,
}

impl Point {
    fn error(&self) -> f64 {
        self.solver - self.reference
    }
    fn tolerance(&self) -> f64 {
        (0.05 * self.reference).max(25.0)
    }
}

/// Data rows of a CSV (comments and header skipped), split on commas.
fn rows(csv: &str) -> Vec<Vec<&str>> {
    csv.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("time_min"))
        .map(|l| l.split(',').collect())
        .collect()
}

/// Runs the solver for `minutes` and returns the field at each of `capture` minutes.
fn run(
    section: &RectSection,
    cell: f64,
    dt: f64,
    minutes: usize,
    capture: &[usize],
) -> Vec<(usize, Vec<f64>)> {
    let mesh = section.mesh(cell);
    let steps = (minutes as f64 * 60.0 / dt).round() as usize;
    let mut out = Vec::new();
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries(),
        dt,
        steps,
        |n, t| {
            let min = n as f64 * dt / 60.0;
            for &c in capture {
                if (min - c as f64).abs() < 1e-9 {
                    out.push((c, t.to_vec()));
                }
            }
        },
    )
    .expect("Picard converges");
    out
}

/// Slab strip 10 mm wide, 200 mm deep, fire below, laterally adiabatic.
fn slab_points() -> Vec<Point> {
    let section = RectSection {
        b: 0.01,
        h: 0.2,
        bottom: Exposure::Fire,
        right: Exposure::Adiabatic,
        top: Exposure::Ambient,
        left: Exposure::Adiabatic,
    };
    let cell = 0.002;
    let fields = run(&section, cell, DT, 240, &[30, 60, 90, 120, 180, 240]);
    rows(SLAB_CSV)
        .iter()
        .map(|r| {
            let (time, depth): (usize, f64) = (r[0].parse().unwrap(), r[1].parse().unwrap());
            let field = &fields.iter().find(|(m, _)| *m == time).unwrap().1;
            Point {
                time,
                label: format!("depth={depth} mm"),
                reference: r[2].parse().unwrap(),
                solver: section.interpolate(cell, field, 0.005, depth / 1000.0),
            }
        })
        .collect()
}

/// Beam half section (symmetry plane on the right), `nx` x `ny` cells, time step `dt` [s].
fn beam_points(nx: usize, ny: usize, dt: f64) -> Vec<Point> {
    let section = RectSection {
        b: 0.15,
        h: 0.6,
        bottom: Exposure::Fire,
        right: Exposure::Adiabatic,
        top: Exposure::Ambient,
        left: Exposure::Fire,
    };
    let cell = 0.15 / nx as f64;
    assert_eq!(section.cells(cell), (nx, ny));
    let fields = run(&section, cell, dt, 120, &[60, 90, 120]);
    rows(BEAM_CSV)
        .iter()
        .map(|r| {
            let time: usize = r[0].parse().unwrap();
            let (x, y): (f64, f64) = (r[1].parse().unwrap(), r[2].parse().unwrap());
            let field = &fields.iter().find(|(m, _)| *m == time).unwrap().1;
            Point {
                time,
                label: format!("x={x} y={y} [mm] {}", r[4]),
                reference: r[3].parse().unwrap(),
                solver: section.interpolate(cell, field, x / 1000.0, y / 1000.0),
            }
        })
        .collect()
}

/// Prints the table and returns (max |error|, mean |error|, worst point index).
fn report(name: &str, pts: &[Point]) -> (f64, f64, usize) {
    eprintln!("{name}\n time label ref solver error tol");
    for p in pts {
        eprintln!(
            "{:5} {:28} {:7.1} {:7.1} {:+7.1} {:5.1}{}",
            p.time,
            p.label,
            p.reference,
            p.solver,
            p.error(),
            p.tolerance(),
            if p.error().abs() > p.tolerance() {
                "  FAIL"
            } else {
                ""
            }
        );
    }
    for time in [30, 60, 90, 120, 180, 240] {
        let e: Vec<f64> = pts
            .iter()
            .filter(|p| p.time == time)
            .map(|p| p.error().abs())
            .collect();
        if !e.is_empty() {
            let mean = e.iter().sum::<f64>() / e.len() as f64;
            eprintln!(
                "  t={time:3} min: max {:.1}, mean {mean:.1}",
                e.iter().fold(0.0, |a: f64, &b| a.max(b))
            );
        }
    }
    let worst = (0..pts.len())
        .max_by(|&a, &b| pts[a].error().abs().total_cmp(&pts[b].error().abs()))
        .unwrap();
    let max = pts[worst].error().abs();
    let mean = pts.iter().map(|p| p.error().abs()).sum::<f64>() / pts.len() as f64;
    eprintln!(
        "  max {max:.1} (t={} {}), mean {mean:.1}",
        pts[worst].time, pts[worst].label
    );
    (max, mean, worst)
}

fn assert_within_tolerance(pts: &[Point]) {
    for p in pts {
        assert!(
            p.error().abs() <= p.tolerance(),
            "t={} {}: ref {} solver {:.1} error {:+.1}",
            p.time,
            p.label,
            p.reference,
            p.solver,
            p.error()
        );
    }
}

#[test]
fn slab_matches_annex_a() {
    assert_eq!(rows(SLAB_CSV).len(), 54);
    let pts = slab_points();
    let (max, _, _) = report("slab 200 mm", &pts);
    assert_within_tolerance(&pts);
    // Measured max |error| 9.7 C (240 min, 20 mm); bound about 1.25x. Same with 10 mm and 2 mm lateral cells.
    assert!(max < 12.5, "slab max error regressed: {max}");
}

#[test]
fn beam_matches_annex_a() {
    assert_eq!(rows(BEAM_CSV).len(), 49);
    let pts = beam_points(30, 120, 30.0);
    let (max, _, _) = report("beam 600x300 (scan lines y = 250, x = 130, y = 50)", &pts);
    assert_within_tolerance(&pts);
    // Measured max abs error 23.8 C (120 min, x = 45.5 mm, y = 250 mm), mean 7.0 C over 49 points;
    // corner points (y = 50 mm) +8.4, +21.3, +9.7 C. Bound about 1.25x.
    assert!(max < 30.0, "beam max error regressed: {max}");
}

#[test]
#[ignore = "slow: run with --release -- --ignored --nocapture"]
fn refinement_sensitivity() {
    for (nx, ny, dt) in [
        (15, 60, 30.0),
        (30, 120, 30.0),
        (60, 240, 30.0),
        (30, 120, 60.0),
        (30, 120, 15.0),
    ] {
        let pts = beam_points(nx, ny, dt);
        let (max, mean, w) = report(&format!("beam nx={nx} ny={ny} dt={dt}"), &pts);
        eprintln!("REFINEMENT nx={nx} ny={ny} dt={dt}: max {max:.2} mean {mean:.2} (point {w})");
    }
}
