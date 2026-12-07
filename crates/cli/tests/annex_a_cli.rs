//! End-to-end tests of the `calcina` binary: it must reproduce the EN 1992-1-2
//! Annex A cases (rule: |ΔT| <= max(5 %, 25 °C)) and agree with the core solver.

use calcina_core::section::{DEFAULT_CONCRETE, DT, Exposure, RectSection, T_INITIAL};
use calcina_core::thermal2d::solve;
use std::process::{Command, Output};

const SLAB_CSV: &str = include_str!("../../../docs/validation/ec2_annex_a/slab_200.csv");
const BEAM_CSV: &str = include_str!("../../../docs/validation/ec2_annex_a/beam_600x300.csv");

fn calcina(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_calcina"))
        .args(args)
        .output()
        .unwrap()
}

/// Runs the binary with `--out` to a unique temp file; returns the data rows
/// as (minute, x_mm, y_mm, temp_c, tmax_c).
fn run_csv(name: &str, args: &[&str]) -> Vec<[f64; 5]> {
    let path = std::env::temp_dir().join(format!("calcina_{name}_{}.csv", std::process::id()));
    let path_s = path.to_str().unwrap();
    let mut full = args.to_vec();
    full.extend(["--out", path_s]);
    let out = calcina(&full);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("time_min"))
        .map(|l| {
            let v: Vec<f64> = l.split(',').map(|c| c.parse().unwrap()).collect();
            [v[0], v[1], v[2], v[3], v[4]]
        })
        .collect()
}

fn data_rows(csv: &str) -> Vec<Vec<&str>> {
    csv.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("time_min"))
        .map(|l| l.split(',').collect())
        .collect()
}

/// Core solve on `section`; returns (minute, field) for each of `minutes`.
fn core_fields(section: &RectSection, cell: f64, minutes: &[usize]) -> Vec<(usize, Vec<f64>)> {
    let last = *minutes.iter().max().unwrap();
    let mut out = Vec::new();
    solve(
        &section.mesh(cell),
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries(),
        DT,
        last * 2,
        |n, t| {
            if n % 2 == 0 && minutes.contains(&(n / 2)) {
                out.push((n / 2, t.to_vec()));
            }
        },
    )
    .unwrap();
    out
}

/// Checks CLI rows against Annex A references `(minute, x_mm, y_mm, ref)` and the core solve.
fn check(rows: &[[f64; 5]], refs: &[(usize, f64, f64, f64)], section: &RectSection, cell: f64) {
    let minutes: Vec<usize> = refs.iter().map(|r| r.0).collect();
    let fields = core_fields(section, cell, &minutes);
    for &(min, x, y, reference) in refs {
        let row = rows
            .iter()
            .find(|r| r[0] == min as f64 && (r[1] - x).abs() < 1e-9 && (r[2] - y).abs() < 1e-9)
            .unwrap_or_else(|| panic!("no row for t={min} ({x}, {y})"));
        let tol = (0.05 * reference).max(25.0);
        assert!(
            (row[3] - reference).abs() <= tol,
            "t={min} ({x}, {y}): cli {} ref {reference}",
            row[3]
        );
        let field = &fields.iter().find(|(m, _)| *m == min).unwrap().1;
        let core = section.interpolate(cell, field, x / 1000.0, y / 1000.0);
        assert!(
            (row[3] - core).abs() < 0.001,
            "t={min} ({x}, {y}): cli {} core {core}",
            row[3]
        );
    }
}

#[test]
fn cli_reproduces_annex_a_slab() {
    let section = RectSection {
        b: 0.01,
        h: 0.2,
        bottom: Exposure::Fire,
        right: Exposure::Adiabatic,
        top: Exposure::Ambient,
        left: Exposure::Adiabatic,
    };
    let refs: Vec<(usize, f64, f64, f64)> = data_rows(SLAB_CSV)
        .iter()
        .map(|r| {
            (
                r[0].parse().unwrap(),
                5.0,
                r[1].parse().unwrap(),
                r[2].parse().unwrap(),
            )
        })
        .collect();
    let points = refs
        .iter()
        .map(|r| format!("5,{}", r.2))
        .collect::<Vec<_>>()
        .join(";");
    let rows = run_csv(
        "slab",
        &[
            "--b",
            "10",
            "--h",
            "200",
            "--fire",
            "bottom",
            "--adiabatic",
            "left,right",
            "--cell",
            "2",
            "--minutes",
            "240",
            "--every",
            "30",
            "--points",
            &points,
        ],
    );
    check(&rows, &refs, &section, 0.002);
}

#[test]
fn cli_reproduces_annex_a_beam() {
    let section = RectSection {
        b: 0.15,
        h: 0.6,
        bottom: Exposure::Fire,
        right: Exposure::Adiabatic,
        top: Exposure::Ambient,
        left: Exposure::Fire,
    };
    let refs: Vec<(usize, f64, f64, f64)> = data_rows(BEAM_CSV)
        .iter()
        .map(|r| {
            (
                r[0].parse().unwrap(),
                r[1].parse().unwrap(),
                r[2].parse().unwrap(),
                r[3].parse().unwrap(),
            )
        })
        .collect();
    let mut points: Vec<String> = refs.iter().map(|r| format!("{},{}", r.1, r.2)).collect();
    points.sort();
    points.dedup();
    let rows = run_csv(
        "beam",
        &[
            "--b",
            "150",
            "--h",
            "600",
            "--fire",
            "bottom,left",
            "--adiabatic",
            "right",
            "--cell",
            "5",
            "--minutes",
            "120",
            "--every",
            "30",
            "--points",
            &points.join(";"),
        ],
    );
    check(&rows, &refs, &section, 0.005);
}

#[test]
fn bad_input_exits_nonzero() {
    let ok = ["--h", "100", "--fire", "bottom", "--minutes", "10"];
    let cases: [&[&str]; 5] = [
        &["--b", "-1"],
        &["--b", "100", "--cell", "200"],
        &["--b", "100", "--every", "0"],
        &["--b", "100", "--every", "11"],
        &["--b", "100", "--adiabatic", "bottom"],
    ];
    for extra in cases {
        let mut args = ok.to_vec();
        args.extend(extra);
        let out = calcina(&args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{extra:?}");
        assert!(err.starts_with("error:"), "{extra:?}: {err}");
        assert!(!err.contains("panicked"), "{extra:?}: {err}");
    }
    // Input bounds: too many nodes, too long a fire (no duplicated flags).
    let cases: [&[&str]; 3] = [
        &["--minutes", "10", "--cell", "0.00001"],
        &["--minutes", "10", "--cell", "1e-300"],
        &["--minutes", "100000"],
    ];
    for extra in cases {
        let mut args = vec!["--b", "100", "--h", "100", "--fire", "bottom"];
        args.extend(extra);
        let out = calcina(&args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{extra:?}");
        assert!(err.starts_with("error:"), "{extra:?}: {err}");
        assert!(!err.contains("panicked"), "{extra:?}: {err}");
    }
}

#[test]
fn every_and_points_limit_rows() {
    let base = [
        "--b",
        "100",
        "--h",
        "100",
        "--fire",
        "bottom",
        "--minutes",
        "10",
        "--cell",
        "50",
    ];
    // 3 x 3 nodes, reports at 0, 5, 10 min.
    let nodes = run_csv("rows_nodes", &[&base[..], &["--every", "5"]].concat());
    assert_eq!(nodes.len(), 9 * 3);
    // 2 points, reports at 0, 2, 4, 6, 8, 10 min.
    let pts = run_csv(
        "rows_pts",
        &[&base[..], &["--every", "2", "--points", "0,0;50,50"]].concat(),
    );
    assert_eq!(pts.len(), 2 * 6);
    // Running max never below the current temperature.
    assert!(pts.iter().all(|r| r[4] >= r[3] - 1e-9));
}
