//! Native command line for Calcina: runs a section under ISO 834, ASTM E119 or a parametric fire and writes
//! temperatures over time as CSV. The section is either a rectangle given by flags
//! (`--b`, `--h`, `--fire`, ...) or any template of a project file (`--project`).
//!
//! Lengths on the command line are in millimetres [mm], times in minutes [min];
//! internally everything is SI. Temperatures are in °C. User input is validated
//! here, before the core (which panics on invalid input) is called.

use calcina_core::mechanics::{
    ThermalHistory,
    check::Analysis,
    comparison::{Comparison, ComparisonRequest},
};
use calcina_core::mesh::{Mesh, face};
use calcina_core::project::{Fire, MAX_PARAMETRIC_MINUTES, Project, Shape};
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
    about = "Fire resistance of reinforced-concrete sections: ISO 834, ASTM E119 or parametric transient thermal analysis (EN 1992-1-2:2004 concrete), CSV output."
)]
pub struct Args {
    /// Project file (JSON v1–v4, up to 480 min for parametric fires) with section, exposures, fire and duration instead of
    /// --b/--h/--fire/--adiabatic/--minutes. Lengths in the file are in mm; see
    /// docs/examples/tee.json
    #[arg(
        long,
        conflicts_with_all = ["b", "h", "fire", "adiabatic", "minutes"]
    )]
    pub project: Option<std::path::PathBuf>,
    /// Section width b [mm]
    #[arg(
        long,
        allow_negative_numbers = true,
        required_unless_present = "project"
    )]
    pub b: Option<f64>,
    /// Section height h [mm]
    #[arg(
        long,
        allow_negative_numbers = true,
        required_unless_present = "project"
    )]
    pub h: Option<f64>,
    /// Faces exposed to ISO 834 fire (comma list of bottom,right,top,left)
    #[arg(long, required_unless_present = "project", value_delimiter = ',')]
    pub fire: Vec<FaceArg>,
    /// Adiabatic faces, e.g. a symmetry plane. Faces in neither list are ambient (20 °C, h = 4 W/m²K)
    #[arg(long, value_delimiter = ',')]
    pub adiabatic: Vec<FaceArg>,
    /// Fire duration [min], at most 1440
    #[arg(long, required_unless_present = "project")]
    pub minutes: Option<u32>,
    /// Target mesh cell size [mm]. The mesh must not exceed 1,000,000 nodes, nor may the
    /// estimate (width/cell + 1)(height/cell + 1) of the bounding box. Each interval between
    /// vertex coordinates gets at least 4 cells, so thin parts (a T web) are refined
    /// automatically and can raise the real count above the estimate
    #[arg(long, default_value_t = 10.0, allow_negative_numbers = true)]
    pub cell: f64,
    /// Thermal CSV output interval [min]
    #[arg(long, default_value_t = 5)]
    pub every: u32,
    /// Output only at these points: "x,y;x,y" [mm] from the bottom-left corner
    /// (x from the left face, y from the bottom face); must lie inside the section.
    /// Default: every node
    #[arg(long)]
    pub points: Option<String>,
    /// Separate mechanical CSV, one row per minute including zero [kN·m, kN]
    #[arg(long, requires = "project", value_name = "CSV")]
    pub check: Option<std::path::PathBuf>,
    /// Full mechanical results as JSON, including bar temperatures and GFRP anchorage warnings
    #[arg(long, requires = "project", value_name = "JSON")]
    pub results: Option<std::path::PathBuf>,
    /// Input JSON with optional start and end anchorage fields by minute [°C]
    #[arg(long, requires = "results", value_name = "JSON")]
    pub end_fields: Option<std::path::PathBuf>,
    /// Input JSON for a variants, models or sweep comparison on the same thermal history
    #[arg(long, requires_all = ["project", "comparison"], value_name = "JSON")]
    pub compare: Option<std::path::PathBuf>,
    /// JSON output for --compare
    #[arg(long, requires = "compare", value_name = "JSON")]
    pub comparison: Option<std::path::PathBuf>,
    /// Gas temperatures and fire parameters as JSON, with or without reinforcement
    #[arg(long, value_name = "JSON")]
    pub thermal_trace: Option<std::path::PathBuf>,
    /// JSON calculation trace at one minute (default: final minute)
    #[arg(long, requires = "project", value_name = "JSON")]
    pub trace: Option<std::path::PathBuf>,
    /// Minute for --trace [min], including zero
    #[arg(long, requires = "trace", value_name = "N")]
    pub trace_minute: Option<u32>,
    /// Thermal output file (default: stdout)
    #[arg(long)]
    pub out: Option<std::path::PathBuf>,
}

/// Exposure of each face from the two face lists; fails if a face is in both.
fn exposures(args: &Args, b: f64, h: f64) -> Result<Section, String> {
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
    let rect = Section::rect(b / 1000.0, h / 1000.0).map_err(|e| e.to_string())?;
    let mut edges = rect.edges().to_vec();
    for (edge, exposure) in edges.iter_mut().zip(e) {
        edge.exposure = exposure;
    }
    Section::new(edges).map_err(|e| e.to_string())
}

/// Parses `"x,y;x,y"` [mm] into points [m]; every point must lie inside the section.
fn parse_points(s: &str, b_mm: f64, h_mm: f64) -> Result<Vec<[f64; 2]>, String> {
    s.split(';')
        .map(|p| {
            let bad = || format!("bad point \"{p}\": expected \"x,y\" in mm");
            let (x, y) = p.split_once(',').ok_or_else(bad)?;
            let x: f64 = x.trim().parse().map_err(|_| bad())?;
            let y: f64 = y.trim().parse().map_err(|_| bad())?;
            if !(x.is_finite() && y.is_finite()) {
                return Err(bad());
            }
            if !(0.0..=b_mm).contains(&x) || !(0.0..=h_mm).contains(&y) {
                return Err(format!(
                    "point ({x}, {y}) mm is outside the section {} x {} mm",
                    b_mm, h_mm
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

/// A validated analysis, ready to solve.
/// An output point [m] and where it sits on the mesh.
#[derive(Debug)]
struct OutPoint {
    /// Coordinates [m]
    xy: [f64; 2],
    /// Containing triangle (index into `Mesh::triangles`)
    tri: usize,
    /// Barycentric weights in that triangle (sum 1)
    weights: [f64; 3],
}

#[derive(Debug)]
struct Case {
    project: Option<Project>,
    section: Section,
    /// Fire duration [min]
    minutes: u32,
    /// `#` lines describing the section and exposures
    header: Vec<String>,
    /// Mesh with cells of `cell_mm`, built once in validation
    mesh: Mesh,
    /// Output points, located once on `mesh`; `None` = every node
    points: Option<Vec<OutPoint>>,
    /// Mesh cell size [mm]
    cell_mm: f64,
    /// Output interval [min]
    every: u32,
}

/// Checks the numbers shared by both input paths. `minutes_name` is how the user spelled
/// the duration (`--minutes` or `duration_min`).
fn check_numbers(
    args: &Args,
    (w, h): (f64, f64),
    minutes: u32,
    minutes_name: &str,
) -> Result<(), String> {
    if args.cell > w.min(h) {
        return Err(format!(
            "--cell ({}) must not exceed the smaller section side ({} mm)",
            args.cell,
            w.min(h)
        ));
    }
    // Estimate from the bounding box, to avoid allocating an absurd mesh. It can fall short of
    // the real node count, which `validate` checks once the mesh is built.
    let nodes = (w / args.cell + 1.0) * (h / args.cell + 1.0);
    if nodes > MAX_NODES {
        return Err(format!(
            "mesh would have about {nodes:.3e} nodes, above the limit of {MAX_NODES}; use a larger --cell"
        ));
    }
    if minutes > MAX_MINUTES {
        return Err(format!("{minutes_name} must be at most {MAX_MINUTES}"));
    }
    if minutes < 1 {
        return Err(format!("{minutes_name} must be at least 1"));
    }
    if args.every < 1 || args.every > minutes {
        return Err(format!(
            "--every must be between 1 and {minutes_name} ({minutes}), got {}",
            args.every
        ));
    }
    Ok(())
}

fn positive(name: &str, v: f64) -> Result<(), String> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(format!("{name} must be a positive number, got {v}"))
    }
}

/// Readable description of a project shape, lengths in mm.
fn describe(shape: &Shape) -> String {
    match *shape {
        Shape::Rect { b, h } => format!("rect b = {b} mm, h = {h} mm"),
        Shape::Slab { h } => format!("slab h = {h} mm"),
        Shape::Tee { bf, hf, bw, h } => {
            format!("tee bf = {bf} mm, hf = {hf} mm, bw = {bw} mm, h = {h} mm")
        }
        Shape::IBeam {
            bft,
            hft,
            bw,
            bfb,
            hfb,
            h,
        } => format!(
            "i_beam bft = {bft} mm, hft = {hft} mm, bw = {bw} mm, bfb = {bfb} mm, hfb = {hfb} mm, h = {h} mm"
        ),
    }
}

/// Validates the arguments and resolves them into a [`Case`].
fn validate(args: &Args) -> Result<Case, String> {
    let (section, (w, h), minutes, header, project) = match &args.project {
        None => {
            let b = args.b.expect("clap requires --b without --project");
            let h = args.h.expect("clap requires --h without --project");
            let minutes = args
                .minutes
                .expect("clap requires --minutes without --project");
            for (name, v) in [("--b", b), ("--h", h), ("--cell", args.cell)] {
                positive(name, v)?;
            }
            let names = |v: &[FaceArg]| {
                if v.is_empty() {
                    return "none".to_string();
                }
                v.iter()
                    .map(|f| format!("{f:?}").to_lowercase())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let header = vec![
                format!("# section: b = {b} mm, h = {h} mm"),
                format!(
                    "# fire faces: {}; adiabatic faces: {}; other faces ambient 20 C",
                    names(&args.fire),
                    names(&args.adiabatic)
                ),
            ];
            check_numbers(args, (b, h), minutes, "--minutes")?;
            (exposures(args, b, h)?, (b, h), minutes, header, None)
        }
        Some(path) => {
            positive("--cell", args.cell)?;
            let shown = path.display();
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read project file {shown}: {e}"))?;
            let project = Project::from_json(&text).map_err(|e| format!("{shown}: {e}"))?;
            if matches!(project.fire, Fire::Parametric(_))
                && project.duration_min > MAX_PARAMETRIC_MINUTES
            {
                return Err(format!(
                    "{shown}: duration_min must be at most {MAX_PARAMETRIC_MINUTES} for parametric fires"
                ));
            }
            let section = project.section().map_err(|e| format!("{shown}: {e}"))?;
            // Sections start at the origin, so the maximum vertex is the bounding box.
            let corner = section.edges().iter().fold([0.0_f64; 2], |m, e| {
                [m[0].max(e.start[0]), m[1].max(e.start[1])]
            });
            let size = (corner[0] * 1000.0, corner[1] * 1000.0);
            // m to mm, rounded to 1e-6 mm to hide float noise (0.16 * 1000 = 159.99999999999997)
            let mm = |v: f64| (v * 1e9).round() / 1e6;
            let edges: Vec<String> = section
                .edges()
                .iter()
                .map(|e| {
                    format!("{},{} {:?}", mm(e.start[0]), mm(e.start[1]), e.exposure).to_lowercase()
                })
                .collect();
            let header = vec![
                format!("# project: {shown}"),
                format!("# section: {}", describe(&project.section)),
                format!(
                    "# edges (start x,y [mm]: exposure), CCW from lowest-left: {}",
                    edges.join("; ")
                ),
            ];
            check_numbers(args, size, project.duration_min, "duration_min")?;
            (section, size, project.duration_min, header, Some(project))
        }
    };
    if args.trace_minute.is_some_and(|m| m > minutes) {
        return Err(format!("--trace-minute must be between 0 and {minutes}"));
    }
    let mesh = section.mesh(args.cell / 1000.0);
    if mesh.nodes.len() as f64 > MAX_NODES {
        return Err(format!(
            "mesh has {} nodes, above the limit of {MAX_NODES}; use a larger --cell or thicker details",
            mesh.nodes.len()
        ));
    }
    let points = match args.points.as_deref() {
        None => None,
        Some(s) => {
            let mut out = Vec::new();
            for [x, y] in parse_points(s, w, h)? {
                // The bounding box admits the void of a T or I; the mesh covers exactly the polygon.
                let (tri, weights) = mesh.locate(x, y).ok_or_else(|| {
                    format!(
                        "point ({}, {}) mm is outside the section",
                        x * 1000.0,
                        y * 1000.0
                    )
                })?;
                out.push(OutPoint {
                    xy: [x, y],
                    tri,
                    weights,
                });
            }
            Some(out)
        }
    };
    Ok(Case {
        project,
        section,
        mesh,
        minutes,
        header,
        points,
        cell_mm: args.cell,
        every: args.every,
    })
}

/// Writes the CSV for a validated case to `out`.
///
/// Returns the solver result and the running per-node maximum accumulated from
/// the reported steps (equal to `Solution::t_max`).
fn write_case<W: Write>(
    case: &Case,
    out: &mut W,
    mut on_minute: impl FnMut(usize, &[f64]) -> Result<(), Box<dyn Error>>,
) -> Result<(Solution, Vec<f64>), Box<dyn Error>> {
    let Case {
        section,
        mesh,
        points,
        ..
    } = case;
    let fire = case.project.as_ref().map_or(Fire::Iso834, |p| p.fire);
    let bcs = section.boundaries_for(fire.gas());
    let fire_name = match fire {
        Fire::Iso834 => "ISO 834",
        Fire::AstmE119 => "ASTM E119",
        Fire::Parametric(_) => "EN 1991-1-2 Annex A",
    };

    writeln!(out, "# calcina {}", env!("CARGO_PKG_VERSION"))?;
    for line in &case.header {
        writeln!(out, "{line}")?;
    }
    writeln!(
        out,
        "# fire: {fire_name}; concrete: EN 1992-1-2:2004 u=1.5 % lower lambda"
    )?;
    writeln!(out, "# cell = {} mm, dt = {} s", case.cell_mm, DT)?;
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
        let res = match points {
            None => mesh
                .nodes
                .iter()
                .zip(t.iter().zip(tmax))
                .try_for_each(|(n, (&temp, &tm))| row(n[0], n[1], temp, tm)),
            Some(pts) => pts.iter().try_for_each(|p| {
                row(
                    p.xy[0],
                    p.xy[1],
                    mesh.eval(t, p.tri, p.weights),
                    mesh.eval(tmax, p.tri, p.weights),
                )
            }),
        };
        io_err = res.err();
    };

    on_minute(0, &tmax)?;
    emit(0, &tmax, &tmax);
    let steps_per_minute = (60.0 / DT) as usize;
    let mut mechanical_result = Ok(());
    let steps_per_report = (case.every as f64 * 60.0 / DT).round() as usize;
    let steps = (case.minutes as f64 * 60.0 / DT).round() as usize;
    let solution = solve(
        mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &bcs,
        DT,
        steps,
        |n, t| {
            if n.is_multiple_of(steps_per_minute) && mechanical_result.is_ok() {
                mechanical_result = on_minute(n / steps_per_minute, t);
            }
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
    mechanical_result?;
    out.flush()?;
    Ok((solution, tmax))
}

/// Check aliases before truncating any output, including the project itself.
fn distinct_paths(args: &Args) -> io::Result<()> {
    let mut seen = Vec::new();
    for path in [
        &args.project,
        &args.end_fields,
        &args.compare,
        &args.out,
        &args.check,
        &args.trace,
        &args.thermal_trace,
        &args.results,
        &args.comparison,
    ]
    .into_iter()
    .flatten()
    {
        let resolved = match path.canonicalize() {
            Ok(p) => p,
            Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
                let parent = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(std::path::Path::new("."));
                parent.canonicalize()?.join(path.file_name().ok_or(e)?)
            }
            Err(e) => return Err(e),
        };
        let mut duplicate = seen.contains(&resolved);
        #[cfg(unix)]
        if let Ok(meta) = resolved.metadata() {
            use std::os::unix::fs::MetadataExt;
            duplicate |= seen
                .iter()
                .filter_map(|p| p.metadata().ok())
                .any(|other| other.dev() == meta.dev() && other.ino() == meta.ino());
        }
        if duplicate {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "input and output paths must be distinct: {}",
                    path.display()
                ),
            ));
        }
        seen.push(resolved);
    }
    Ok(())
}

/// Runs one thermal solve and writes independent thermal and mechanical outputs.
pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let case = validate(args)?;
    distinct_paths(args)?;
    let project = || {
        case.project
            .as_ref()
            .ok_or("mechanical output requires --project")
    };
    let mechanics = if args.check.is_some() || args.trace.is_some() || args.results.is_some() {
        let fields = args
            .end_fields
            .as_ref()
            .map(std::fs::read_to_string)
            .transpose()?;
        Some(Analysis::new(project()?, &case.mesh, fields.as_deref())?)
    } else {
        None
    };
    let request = match (&args.compare, &args.comparison) {
        (Some(input), Some(output)) => {
            let request = ComparisonRequest::from_json(&std::fs::read_to_string(input)?)?;
            request.validate(project()?, &case.mesh)?;
            Some((request, output))
        }
        (None, None) => None,
        _ => return Err("--compare and --comparison must be supplied together".into()),
    };
    let fire = case.project.as_ref().map_or(Fire::Iso834, |p| p.fire);
    let mut history = ThermalHistory::new(fire);
    let retain = args.results.is_some() || request.is_some();
    let mut frames = Vec::new();
    let actions = case
        .project
        .as_ref()
        .and_then(|p| p.actions)
        .unwrap_or_default();
    let mut csv = args
        .check
        .as_ref()
        .map(File::create)
        .transpose()?
        .map(BufWriter::new);
    if let Some(out) = &mut csv {
        let header = if mechanics.as_ref().is_some_and(Analysis::is_aci) {
            "time_min,m_n_fi_sagging_knm,m_n_fi_hogging_knm,v_n_fi_kn,m_ed_fi_knm,v_ed_fi_kn"
        } else {
            "time_min,m_rd_fi_500_sagging_knm,m_rd_fi_500_hogging_knm,m_rd_fi_zones_sagging_knm,m_rd_fi_zones_hogging_knm,v_rd_fi_kn,m_ed_fi_knm,v_ed_fi_kn"
        };
        writeln!(out, "{header}")?;
    }
    let trace_minute = args.trace_minute.unwrap_or(case.minutes) as usize;
    let mut trace = args
        .trace
        .as_ref()
        .map(File::create)
        .transpose()?
        .map(BufWriter::new);
    let mut thermal: Box<dyn Write> = match &args.out {
        Some(path) => Box::new(File::create(path)?),
        None => Box::new(io::stdout().lock()),
    };
    write_case(&case, &mut BufWriter::new(&mut thermal), |minute, t| {
        if retain {
            frames.push(t.to_vec());
        }
        let Some(method) = &mechanics else {
            return Ok(());
        };
        let t = history.advance(t);
        if let Some(out) = &mut csv {
            let point = method.point(minute, t)?;
            write!(out, "{minute}")?;
            let mut cell = |value: Option<f64>| -> io::Result<()> {
                write!(out, ",")?;
                if let Some(v) = value {
                    write!(out, "{v}")?;
                }
                Ok(())
            };
            for bending in std::iter::once(point.flexure).chain(point.zones) {
                cell(bending.sagging.moment().map(|m| m / 1000.0))?;
                cell(bending.hogging.moment().map(|m| m / 1000.0))?;
            }
            if !method.is_aci() && point.zones.is_none() {
                cell(None)?;
                cell(None)?;
            }
            cell(point.shear.and_then(|s| s.resistance_n).map(|v| v / 1000.0))?;
            cell(actions.m_ed_fi_knm)?;
            cell(actions.v_ed_fi_kn)?;
            writeln!(out)?;
        }
        if minute == trace_minute
            && let Some(out) = &mut trace
        {
            serde_json::to_writer_pretty(&mut *out, &method.trace(minute, t)?)?;
            writeln!(out)?;
            out.flush()?;
        }
        Ok(())
    })?;
    if let Some(out) = &mut csv {
        out.flush()?;
    }
    if let Some(path) = &args.thermal_trace {
        std::fs::write(
            path,
            serde_json::to_vec_pretty(&fire.thermal_trace(case.minutes))?,
        )?;
    }
    if let (Some(path), Some(method)) = (&args.results, &mechanics) {
        let result = method.check(&frames)?;
        let mut out = BufWriter::new(File::create(path)?);
        serde_json::to_writer(&mut out, &result)?;
        out.flush()?;
    }
    if let Some((request, path)) = request {
        let comparison = Comparison::new(project()?, &case.mesh, &frames)?;
        std::fs::write(path, request.execute(&comparison)?)?;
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
        let s = validate(&a).unwrap().section;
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
        let p = parse_points("5,10; 20.5 ,30", 100.0, 100.0).unwrap();
        assert_eq!(p, vec![[0.005, 0.01], [0.0205, 0.03]]);
        assert!(parse_points("0,0;100,100", 100.0, 100.0).is_ok());
    }

    #[test]
    fn malformed_points_are_rejected() {
        for s in ["5", "5,x", "5,10;", "1,2,3", "nan,1"] {
            assert!(parse_points(s, 100.0, 100.0).is_err(), "{s}");
        }
    }

    #[test]
    fn points_on_a_non_round_bbox_are_accepted() {
        // 1001 / 1000 * 1000 is 1000.9999999999999: the bbox is compared in mm.
        assert!(parse_points("1001,5", 1001.0, 100.0).is_ok());
    }

    #[test]
    fn points_outside_are_rejected() {
        for s in ["101,5", "5,-1", "5,101"] {
            let e = parse_points(s, 100.0, 100.0).unwrap_err();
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
    fn real_mesh_above_the_node_limit_is_rejected() {
        // Estimate (200000 + 1)(1 + 1) = 400002 passes, but the single height interval gets
        // 4 cells: (200000 + 1) * 5 = 1000005 nodes.
        let a = args(&[
            "--fire",
            "bottom",
            "--b",
            "200000",
            "--h",
            "1",
            "--cell",
            "1",
            "--minutes",
            "10",
        ])
        .unwrap();
        // Not `unwrap_err`: on failure it would print every node of the accepted case.
        let Err(e) = validate(&a) else {
            panic!("a mesh of 1000005 nodes was accepted");
        };
        assert!(e.contains("1000005 nodes"), "{e}");
    }

    #[test]
    fn csv_header_and_running_tmax() {
        let a = with(&["--fire", "bottom", "--every", "5", "--points", "50,0;50,50"]);
        let mut buf = Vec::new();
        let (sol, tmax) = write_case(&validate(&a).unwrap(), &mut buf, |_, _| Ok(())).unwrap();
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

    #[test]
    fn project_conflicts_with_flags() {
        for flag in [
            ["--b", "100"],
            ["--h", "100"],
            ["--fire", "bottom"],
            ["--adiabatic", "left"],
            ["--minutes", "10"],
        ] {
            let mut v = vec!["--project", "x.json"];
            v.extend(flag);
            assert!(args(&v).is_err(), "{flag:?}");
        }
        assert!(args(&["--project", "x.json", "--cell", "20", "--every", "1"]).is_ok());
    }

    #[test]
    fn flags_path_still_requires_flags() {
        for missing in ["--b", "--h", "--fire", "--minutes"] {
            let v: Vec<&str> = [
                ("--b", "100"),
                ("--h", "100"),
                ("--fire", "bottom"),
                ("--minutes", "10"),
            ]
            .iter()
            .filter(|(k, _)| *k != missing)
            .flat_map(|(k, v)| [*k, *v])
            .collect();
            assert!(args(&v).is_err(), "{missing}");
        }
    }
}
