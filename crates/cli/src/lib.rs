//! Native command line for Calcina: runs a rectangular section under ISO 834
//! and writes temperatures over time as CSV.
//!
//! Lengths on the command line are in millimetres [mm], times in minutes [min];
//! internally everything is SI. Temperatures are in °C. User input is validated
//! here, before the core (which panics on invalid input) is called.

use calcina_core::mesh::face;
use calcina_core::section::{DEFAULT_CONCRETE, DT, Exposure, Section, T_INITIAL};
use calcina_core::thermal2d::{Solution, solve};
use clap::{Parser, ValueEnum};
use std::error::Error;
use std::fs::File;
use std::io::{self, BufWriter, Write};

/// A face of the rectangle, as named on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FaceArg {
    /// Face at y = 0
    Bottom,
    /// Face at x = b
    Right,
    /// Face at y = h
    Top,
    /// Face at x = 0
    Left,
}

/// Command-line arguments.
#[derive(Debug, Clone, Parser)]
#[command(
    version,
    about = "Fire resistance of a reinforced-concrete rectangle: ISO 834 transient thermal analysis (EN 1992-1-2:2004 concrete), CSV output."
)]
pub struct Args {
    /// Section width b [mm]
    #[arg(long, allow_negative_numbers = true)]
    pub b: f64,
    /// Section height h [mm]
    #[arg(long, allow_negative_numbers = true)]
    pub h: f64,
    /// Faces exposed to ISO 834 fire (comma list of bottom,right,top,left)
    #[arg(long, required = true, value_delimiter = ',')]
    pub fire: Vec<FaceArg>,
    /// Adiabatic faces, e.g. a symmetry plane. Faces in neither list are ambient (20 °C, h = 4 W/m²K)
    #[arg(long, value_delimiter = ',')]
    pub adiabatic: Vec<FaceArg>,
    /// Fire duration [min], at most 1440
    #[arg(long)]
    pub minutes: u32,
    /// Target mesh cell size [mm]; (b/cell + 1)(h/cell + 1) must not exceed 1,000,000 nodes
    #[arg(long, default_value_t = 10.0, allow_negative_numbers = true)]
    pub cell: f64,
    /// Output interval [min]
    #[arg(long, default_value_t = 5)]
    pub every: u32,
    /// Output only at these points: "x,y;x,y" [mm] from the bottom-left corner
    /// (x from the left face, y from the bottom face). Default: every node
    #[arg(long)]
    pub points: Option<String>,
    /// Output file (default: stdout)
    #[arg(long)]
    pub out: Option<std::path::PathBuf>,
}

/// Exposure of each face from the two face lists; fails if a face is in both.
fn exposures(args: &Args) -> Result<Section, String> {
    let mut e = [Exposure::Ambient; 4];
    let idx = |f: FaceArg| match f {
        FaceArg::Bottom => face::BOTTOM,
        FaceArg::Right => face::RIGHT,
        FaceArg::Top => face::TOP,
        FaceArg::Left => face::LEFT,
    };
    for &f in &args.fire {
        e[idx(f)] = Exposure::Fire;
    }
    for &f in &args.adiabatic {
        if args.fire.contains(&f) {
            return Err(format!("face {f:?} is in both --fire and --adiabatic"));
        }
        e[idx(f)] = Exposure::Adiabatic;
    }
    let rect = Section::rect(args.b / 1000.0, args.h / 1000.0).map_err(|e| e.to_string())?;
    let mut edges = rect.edges().to_vec();
    for (edge, exposure) in edges.iter_mut().zip(e) {
        edge.exposure = exposure;
    }
    Section::new(edges).map_err(|e| e.to_string())
}

/// Parses `"x,y;x,y"` [mm] into points [m]; every point must lie inside the section.
fn parse_points(s: &str, b: f64, h: f64) -> Result<Vec<[f64; 2]>, String> {
    s.split(';')
        .map(|p| {
            let bad = || format!("bad point \"{p}\": expected \"x,y\" in mm");
            let (x, y) = p.split_once(',').ok_or_else(bad)?;
            let x: f64 = x.trim().parse().map_err(|_| bad())?;
            let y: f64 = y.trim().parse().map_err(|_| bad())?;
            if !(x.is_finite() && y.is_finite()) {
                return Err(bad());
            }
            if !(0.0..=b * 1000.0).contains(&x) || !(0.0..=h * 1000.0).contains(&y) {
                return Err(format!(
                    "point ({x}, {y}) mm is outside the section {} x {} mm",
                    b * 1000.0,
                    h * 1000.0
                ));
            }
            Ok([x / 1000.0, y / 1000.0])
        })
        .collect()
}

/// Largest mesh accepted [nodes].
const MAX_NODES: f64 = 1_000_000.0;
/// Longest fire accepted [min] (24 h).
const MAX_MINUTES: u32 = 1440;

type Validated = (Section, Option<Vec<[f64; 2]>>);

/// Validates the arguments; returns the section and the points [m] (if any).
fn validate(args: &Args) -> Result<Validated, String> {
    for (name, v) in [("--b", args.b), ("--h", args.h), ("--cell", args.cell)] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("{name} must be a positive number, got {v}"));
        }
    }
    if args.cell > args.b.min(args.h) {
        return Err(format!(
            "--cell ({}) must not exceed the smaller section side ({} mm)",
            args.cell,
            args.b.min(args.h)
        ));
    }
    let nodes = (args.b / args.cell + 1.0) * (args.h / args.cell + 1.0);
    if nodes > MAX_NODES {
        return Err(format!(
            "mesh would have about {nodes:.3e} nodes, above the limit of {MAX_NODES}; use a larger --cell"
        ));
    }
    if args.minutes > MAX_MINUTES {
        return Err(format!("--minutes must be at most {MAX_MINUTES}"));
    }
    if args.minutes < 1 {
        return Err("--minutes must be at least 1".to_string());
    }
    if args.every < 1 || args.every > args.minutes {
        return Err(format!(
            "--every must be between 1 and --minutes ({}), got {}",
            args.minutes, args.every
        ));
    }
    let section = exposures(args)?;
    let points = args
        .points
        .as_deref()
        .map(|s| parse_points(s, args.b / 1000.0, args.h / 1000.0))
        .transpose()?;
    Ok((section, points))
}

/// Writes the CSV for validated arguments to `out`.
///
/// Returns the solver result and the running per-node maximum accumulated from
/// the reported steps (equal to `Solution::t_max`).
fn write_csv<W: Write>(args: &Args, out: &mut W) -> Result<(Solution, Vec<f64>), Box<dyn Error>> {
    let (section, points) = validate(args)?;
    let cell = args.cell / 1000.0;
    let mesh = section.mesh(cell)?;
    let bcs = section.boundaries();

    let names = |v: &[FaceArg]| {
        if v.is_empty() {
            return "none".to_string();
        }
        v.iter()
            .map(|f| format!("{f:?}").to_lowercase())
            .collect::<Vec<_>>()
            .join(",")
    };
    writeln!(out, "# calcina {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(out, "# section: b = {} mm, h = {} mm", args.b, args.h)?;
    writeln!(
        out,
        "# fire faces: {}; adiabatic faces: {}; other faces ambient 20 C",
        names(&args.fire),
        names(&args.adiabatic)
    )?;
    writeln!(
        out,
        "# fire: ISO 834; concrete: EN 1992-1-2:2004 u=1.5 % lower lambda"
    )?;
    writeln!(out, "# cell = {} mm, dt = {} s", args.cell, DT)?;
    writeln!(out, "time_min,x_mm,y_mm,temp_c,tmax_c")?;

    let mut tmax = vec![T_INITIAL; mesh.nodes.len()];
    let mut io_err: Option<io::Error> = None;
    let mut emit = |minute: u32, t: &[f64], tmax: &[f64]| {
        if io_err.is_some() {
            return;
        }
        let mut row = |x: f64, y: f64, temp: f64, tm: f64| {
            writeln!(
                out,
                "{minute},{:.3},{:.3},{temp:.3},{tm:.3}",
                x * 1000.0,
                y * 1000.0
            )
        };
        let res = match &points {
            None => mesh
                .nodes
                .iter()
                .zip(t.iter().zip(tmax))
                .try_for_each(|(n, (&temp, &tm))| row(n[0], n[1], temp, tm)),
            Some(pts) => pts.iter().try_for_each(|&[x, y]| {
                row(
                    x,
                    y,
                    section.interpolate(cell, t, x, y),
                    section.interpolate(cell, tmax, x, y),
                )
            }),
        };
        io_err = res.err();
    };

    emit(0, &vec![T_INITIAL; mesh.nodes.len()], &tmax);
    let steps_per_report = (args.every as f64 * 60.0 / DT).round() as usize;
    let steps = (args.minutes as f64 * 60.0 / DT).round() as usize;
    let solution = solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &bcs,
        DT,
        steps,
        |n, t| {
            for (m, &v) in tmax.iter_mut().zip(t) {
                *m = m.max(v);
            }
            if n % steps_per_report == 0 {
                emit((n as f64 * DT / 60.0).round() as u32, t, &tmax);
            }
        },
    )?;
    if let Some(e) = io_err {
        return Err(e.into());
    }
    out.flush()?;
    Ok((solution, tmax))
}

/// Runs the analysis described by `args` and writes the CSV to `--out` or stdout.
pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    validate(args)?;
    match &args.out {
        Some(path) => {
            let mut w = BufWriter::new(File::create(path)?);
            write_csv(args, &mut w)?;
        }
        None => {
            let mut w = BufWriter::new(io::stdout().lock());
            write_csv(args, &mut w)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(extra: &[&str]) -> Result<Args, clap::Error> {
        let mut v = vec!["calcina"];
        v.extend(extra);
        Args::try_parse_from(v)
    }

    const BASE: [&str; 8] = [
        "--b",
        "100",
        "--h",
        "100",
        "--minutes",
        "10",
        "--cell",
        "10",
    ];

    fn with(extra: &[&str]) -> Args {
        let mut v = BASE.to_vec();
        v.extend(extra);
        args(&v).unwrap()
    }

    #[test]
    fn face_lists_parse() {
        let a = with(&["--fire", "bottom,left", "--adiabatic", "right"]);
        let s = validate(&a).unwrap().0;
        let x = |i: usize| s.edges()[i].exposure;
        assert_eq!(x(face::BOTTOM), Exposure::Fire);
        assert_eq!(x(face::LEFT), Exposure::Fire);
        assert_eq!(x(face::RIGHT), Exposure::Adiabatic);
        assert_eq!(x(face::TOP), Exposure::Ambient);
    }

    #[test]
    fn unknown_face_is_rejected() {
        let mut v = BASE.to_vec();
        v.extend(["--fire", "bottom,side"]);
        assert!(args(&v).is_err());
    }

    #[test]
    fn face_in_both_lists_is_rejected() {
        let a = with(&["--fire", "bottom,left", "--adiabatic", "left"]);
        let e = validate(&a).unwrap_err();
        assert!(e.contains("both"), "{e}");
    }

    #[test]
    fn points_parse() {
        let p = parse_points("5,10; 20.5 ,30", 0.1, 0.1).unwrap();
        assert_eq!(p, vec![[0.005, 0.01], [0.0205, 0.03]]);
        assert!(parse_points("0,0;100,100", 0.1, 0.1).is_ok());
    }

    #[test]
    fn malformed_points_are_rejected() {
        for s in ["5", "5,x", "5,10;", "1,2,3", "nan,1"] {
            assert!(parse_points(s, 0.1, 0.1).is_err(), "{s}");
        }
    }

    #[test]
    fn points_outside_are_rejected() {
        for s in ["101,5", "5,-1", "5,101"] {
            let e = parse_points(s, 0.1, 0.1).unwrap_err();
            assert!(e.contains("outside"), "{e}");
        }
    }

    #[test]
    fn invalid_numbers_are_rejected() {
        // (b, h, minutes, cell, every)
        let cases = [
            ("-1", "100", "10", "10", "5"),
            ("100", "100", "10", "200", "5"),
            ("100", "100", "10", "0", "5"),
            ("100", "100", "10", "10", "0"),
            ("100", "100", "10", "10", "11"),
            ("100", "100", "0", "10", "1"),
        ];
        for (b, h, m, c, e) in cases {
            let a = args(&[
                "--fire",
                "bottom",
                "--b",
                b,
                "--h",
                h,
                "--minutes",
                m,
                "--cell",
                c,
                "--every",
                e,
            ])
            .unwrap();
            assert!(validate(&a).is_err(), "{b} {h} {m} {c} {e}");
        }
    }

    #[test]
    fn csv_header_and_running_tmax() {
        let a = with(&["--fire", "bottom", "--every", "5", "--points", "50,0;50,50"]);
        let mut buf = Vec::new();
        let (sol, tmax) = write_csv(&a, &mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("# calcina "));
        assert!(lines.iter().any(|l| l.starts_with("# section: b = 100 mm")));
        assert!(lines.iter().any(|l| l.contains("ISO 834")));
        assert!(lines.iter().any(|l| l.contains("EN 1992-1-2:2004 u=1.5 %")));
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("# cell = 10 mm, dt = 30 s"))
        );
        let header = lines.iter().position(|l| !l.starts_with('#')).unwrap();
        assert_eq!(lines[header], "time_min,x_mm,y_mm,temp_c,tmax_c");
        // t = 0, 5, 10 min x 2 points
        assert_eq!(lines.len() - header - 1, 3 * 2);
        assert_eq!(sol.t_max, tmax);
    }
}
