//! WASM boundary for the web UI.
//!
//! [`run`] holds all the logic in plain Rust (testable natively); [`simulate`]
//! is a thin `wasm-bindgen` wrapper that turns errors into JS exceptions.
//! Lengths are in metres [m] unless a name says `_mm`, temperatures in °C.

use calcina_core::contour::isotherm;
use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, Exposure, T_INITIAL};
use calcina_core::thermal2d::solve;
use wasm_bindgen::prelude::*;

/// Target mesh cell size [m]; the actual size is `b / round(b / CELL)`, so ≈10 mm.
const CELL: f64 = 0.01;
/// Isotherm level used for `d500` [°C].
const ISO_LEVEL: f64 = 500.0;

/// Result of a simulation. Field data is nodal temperatures [°C] as f32, frame-major.
#[wasm_bindgen]
pub struct Simulation {
    nodes: Vec<f64>,
    triangles: Vec<u32>,
    outline: Vec<f64>,
    minutes: usize,
    frames: Vec<f32>,
    d500: Vec<f32>,
}

#[wasm_bindgen]
impl Simulation {
    /// Node coordinates [m], flat `x0, y0, x1, y1, …` (node `k` is `nodes[2k..2k+2]`).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> Vec<f64> {
        self.nodes.clone()
    }

    /// Triangle connectivity, flat node ids, 3 per triangle (counter-clockwise).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn triangles(&self) -> Vec<u32> {
        self.triangles.clone()
    }

    /// Section vertices [m] in edge order, flat `x, y, …` (closed implicitly).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn outline(&self) -> Vec<f64> {
        self.outline.clone()
    }

    /// Simulated minutes; there are `minutes + 1` frames (frame 0 = initial field).
    #[wasm_bindgen(getter)]
    pub fn minutes(&self) -> usize {
        self.minutes
    }

    /// Nodal temperatures [°C], frame-major: `(minutes + 1) · n_nodes` values.
    ///
    /// Each call copies the whole buffer into a new JS typed array: call it once
    /// from JS and keep the result.
    #[wasm_bindgen(getter)]
    pub fn frames(&self) -> Vec<f32> {
        self.frames.clone()
    }

    /// Depth [mm] of the 500 °C isotherm per frame (see [`run`]).
    ///
    /// Each call copies the whole buffer into a new JS typed array: call it once
    /// from JS and keep the result.
    #[wasm_bindgen(getter)]
    pub fn d500(&self) -> Vec<f32> {
        self.d500.clone()
    }
}

/// Smallest y [m] where `segs` cross the vertical line `x = xm`, if any.
/// Segments lying on the line contribute both end points.
fn min_y_on_axis(segs: &[[[f64; 2]; 2]], xm: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut take = |y: f64| best = Some(best.map_or(y, |b| b.min(y)));
    for [[x1, y1], [x2, y2]] in segs {
        if x1 == x2 {
            if *x1 == xm {
                take(*y1);
                take(*y2);
            }
        } else if (x1 - xm) * (x2 - xm) <= 0.0 {
            take(y1 + (y2 - y1) * (xm - x1) / (x2 - x1));
        }
    }
    best
}

/// Runs the simulation of a project JSON (plain Rust; [`simulate`] wraps it for JS).
///
/// The project is parsed with `Project::from_json` and meshed with cells of ≈10 mm
/// ([`CELL`]); EN 1992-1-2 concrete (u = 1.5 %, 2300 kg/m³ at 20 °C, lower-limit
/// conductivity), initial 20 °C. Fire edges: ISO 834 with h = 25 W/(m²·K) and ε = 0.7;
/// ambient edges: 20 °C with h = 4 W/(m²·K) and ε = 0.7 (convection plus radiation,
/// Picard iteration). Time step 30 s, `duration_min` in 15..=240; one frame per minute
/// plus the initial one. The section's bounding box must be 100..=2000 mm per side.
///
/// `d500[m]` [mm] is the depth of the 500 °C isotherm on the axis x = bbox_width / 2
/// (for a T or I section, the web centre line), measured from y = 0 (minimum y over
/// the crossings of the axis). It is NaN when no fire edge lies on y = 0 or the
/// isotherm does not cross the axis.
pub fn run(project_json: &str) -> Result<Simulation, String> {
    let project = Project::from_json(project_json).map_err(|e| e.to_string())?;
    let section = project.section().map_err(|e| e.to_string())?;
    let duration_min = project.duration_min;
    if !(15..=240).contains(&duration_min) {
        return Err(format!(
            "duration must be between 15 and 240 min, got {duration_min}"
        ));
    }
    // Sections start at the origin, so the bbox is [0, max x] x [0, max y].
    let edges = section.edges();
    let w = edges.iter().map(|e| e.start[0]).fold(0.0, f64::max);
    let hgt = edges.iter().map(|e| e.start[1]).fold(0.0, f64::max);
    // ponytail: bbox limits stand in for a node cap, revisit in M2.8 (the slab template's
    // 10 mm strip fails this, unreachable from the UI until the builder).
    let side_ok = |v: f64| (0.1..=2.0).contains(&v);
    if !side_ok(w) || !side_ok(hgt) {
        return Err(format!(
            "section bounding box must be between 100 and 2000 mm per side, got {:.1} x {:.1} mm",
            w * 1000.0,
            hgt * 1000.0
        ));
    }
    let mesh = section.mesh(CELL);
    let bcs = section.boundaries();
    // Fire on the y = 0 face: the only case where "depth from y = 0" means anything.
    let bottom_fire = (0..edges.len()).any(|i| {
        let (a, b) = (edges[i], edges[(i + 1) % edges.len()]);
        a.exposure == Exposure::Fire && a.start[1] == 0.0 && b.start[1] == 0.0
    });

    let minutes = duration_min as usize;
    let n_nodes = mesh.nodes.len();
    let mut frames: Vec<f32> = Vec::with_capacity((minutes + 1) * n_nodes);
    let mut d500: Vec<f32> = Vec::with_capacity(minutes + 1);

    let mut record = |field: &[f64]| {
        frames.extend(field.iter().map(|&t| t as f32));
        let d = if bottom_fire {
            let segs = isotherm(&mesh, field, ISO_LEVEL);
            min_y_on_axis(&segs, w / 2.0).map_or(f32::NAN, |y| (y * 1000.0) as f32)
        } else {
            f32::NAN
        };
        d500.push(d);
    };

    record(&vec![T_INITIAL; n_nodes]);
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &bcs,
        DT,
        2 * minutes,
        |n, field| {
            if n % 2 == 0 {
                record(field);
            }
        },
    )
    .map_err(|e| e.to_string())?;

    Ok(Simulation {
        nodes: mesh.nodes.iter().flatten().copied().collect(),
        triangles: mesh.triangles.iter().flatten().map(|&i| i as u32).collect(),
        outline: edges.iter().flat_map(|e| e.start).collect(),
        minutes,
        frames,
        d500,
    })
}

/// JS entry point: see [`run`] for the model and the validation ranges.
#[wasm_bindgen]
pub fn simulate(project_json: &str) -> Result<Simulation, JsError> {
    run(project_json).map_err(|e| JsError::new(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calcina_core::section::Section;

    /// Rectangle project JSON; exposure order is bottom, right, top, left.
    fn rect_json(b: f64, h: f64, faces: [bool; 4], dur: u32) -> String {
        let exp: Vec<&str> = faces
            .iter()
            .map(|&on| if on { "\"fire\"" } else { "\"ambient\"" })
            .collect();
        format!(
            "{{\"version\":1,\"section\":{{\"rect\":{{\"b\":{b},\"h\":{h}}}}},\"exposure\":[{}],\"fire\":\"iso834\",\"duration_min\":{dur}}}",
            exp.join(",")
        )
    }

    const TEE: &str = "{\"version\":1,\"section\":{\"tee\":{\"bf\":480,\"hf\":160,\"bw\":160,\"h\":480}},\"fire\":\"iso834\",\"duration_min\":15}";

    /// Bottom, right and left exposed (the default beam).
    const BEAM: [bool; 4] = [true, true, false, true];

    fn beam(duration: u32) -> Simulation {
        run(&rect_json(300.0, 500.0, BEAM, duration)).unwrap()
    }

    fn n_nodes(s: &Simulation) -> usize {
        s.nodes.len() / 2
    }

    #[test]
    fn frame_count_and_initial_frame() {
        let s = beam(120);
        let n = n_nodes(&s);
        assert_eq!(n, 31 * 51);
        assert_eq!(s.minutes, 120);
        assert_eq!(s.frames.len(), 121 * n);
        assert!(s.frames[..n].iter().all(|&t| t == 20.0));
        assert_eq!(s.outline, [0.0, 0.0, 0.3, 0.0, 0.3, 0.5, 0.0, 0.5]);
    }

    #[test]
    fn rect_frames_equal_direct_core_solve() {
        // 300 x 500, bottom/right/left exposed, 15 min: the project path must give
        // bit-identical f32 frames to a direct solve of Section::rect.
        let s = run(&rect_json(300.0, 500.0, BEAM, 15)).unwrap();
        let section = Section::rect(0.3, 0.5).unwrap();
        let mesh = section.mesh(CELL);
        let n = mesh.nodes.len();
        assert_eq!(n, n_nodes(&s));
        let mut checked = 0;
        solve(
            &mesh,
            &DEFAULT_CONCRETE,
            T_INITIAL,
            &section.boundaries(),
            DT,
            30,
            |step, field| {
                if step % 2 == 0 {
                    let m = step / 2;
                    let want: Vec<f32> = field.iter().map(|&t| t as f32).collect();
                    assert_eq!(s.frames[m * n..(m + 1) * n], want[..], "minute {m}");
                    checked += 1;
                }
            },
        )
        .unwrap();
        assert_eq!(checked, 15);
    }

    #[test]
    fn tee_mesh_equals_core_mesh() {
        let s = run(TEE).unwrap();
        let mesh = Project::from_json(TEE)
            .unwrap()
            .section()
            .unwrap()
            .mesh(CELL);
        let nodes: Vec<f64> = mesh.nodes.iter().flatten().copied().collect();
        let tris: Vec<u32> = mesh.triangles.iter().flatten().map(|&i| i as u32).collect();
        assert_eq!(s.nodes, nodes);
        assert_eq!(s.triangles, tris);
        assert_eq!(s.frames.len(), 16 * mesh.nodes.len());
        assert_eq!(s.outline.len(), 2 * 8);
    }

    #[test]
    fn d500_grows_with_time() {
        let s = beam(120);
        assert!(s.d500[0].is_nan());
        // EC2 concrete (u = 1.5 %, lower-limit conductivity) with radiation (ε = 0.7):
        // the bottom surface reaches 500 °C at minute 12 (constant k = 1.6, cp = 900:
        // minute 14; no radiation: 66). Measured d500 [mm] at 60 / 90 / 120 min:
        // 21.56 / 30.78 / 39.91 (constant properties: 36.8 / 58.9 / 86.5).
        assert!(s.d500[10].is_nan());
        assert!(s.d500[12].is_finite());
        for (min, want) in [(60, 21.56), (90, 30.78), (120, 39.91)] {
            assert!(
                (s.d500[min] - want).abs() < 0.5,
                "d500[{min}] = {}",
                s.d500[min]
            );
        }
        let finite: Vec<f32> = s.d500.iter().copied().filter(|d| d.is_finite()).collect();
        assert!(finite.windows(2).all(|w| w[0] <= w[1]), "{finite:?}");
    }

    #[test]
    fn d500_nan_when_bottom_unexposed() {
        let s = run(&rect_json(300.0, 500.0, [false, true, true, true], 60)).unwrap();
        assert!(s.d500.iter().all(|d| d.is_nan()));
    }

    #[test]
    fn d500_on_tee_web_centre_line() {
        let s = run(&TEE.replace("\"duration_min\":15", "\"duration_min\":60")).unwrap();
        assert!(s.d500[60].is_finite() && s.d500[60] > 0.0, "{}", s.d500[60]);
    }

    #[test]
    fn min_y_on_axis_cases() {
        type Seg = [[f64; 2]; 2];
        let cases: [(&str, Vec<Seg>, Option<f64>); 5] = [
            // y = 1 + 2 * (0.5 - 0) / 1 = 2
            ("crossing", vec![[[0.0, 1.0], [1.0, 3.0]]], Some(2.0)),
            (
                "vertical on axis",
                vec![[[0.5, 0.7], [0.5, 0.2]]],
                Some(0.2),
            ),
            (
                "endpoint on axis",
                vec![[[0.5, 0.4], [1.0, 2.0]]],
                Some(0.4),
            ),
            (
                "several crossings",
                vec![
                    [[0.0, 5.0], [1.0, 5.0]],
                    [[0.0, 1.0], [1.0, 3.0]],
                    [[0.0, 9.0], [1.0, 7.0]],
                ],
                Some(2.0),
            ),
            ("no crossing", vec![[[0.0, 1.0], [0.4, 3.0]]], None),
        ];
        for (name, segs, want) in cases {
            let got = min_y_on_axis(&segs, 0.5);
            match (got, want) {
                (Some(g), Some(w)) => assert!((g - w).abs() < 1e-12, "{name}: {g} vs {w}"),
                (None, None) => {}
                _ => panic!("{name}: {got:?} vs {want:?}"),
            }
        }
    }

    #[test]
    fn invalid_inputs_err() {
        let all = [true; 4];
        let off = [false; 4];
        let bad = [
            ("bad json", "not json".to_string()),
            ("width < 100", rect_json(50.0, 500.0, all, 60)),
            ("height > 2000", rect_json(300.0, 5000.0, all, 60)),
            ("duration < 15", rect_json(300.0, 500.0, all, 10)),
            ("duration > 240", rect_json(300.0, 500.0, all, 300)),
            ("no fire edge", rect_json(300.0, 500.0, off, 60)),
            ("slab strip too narrow", slab_json()),
        ];
        for (name, json) in bad {
            assert!(run(&json).is_err(), "{name} should fail");
        }
        let msg = run(&rect_json(50.0, 500.0, all, 60)).err().unwrap();
        assert!(msg.contains("100 and 2000"), "{msg}");
        let msg = run(&rect_json(300.0, 500.0, all, 10)).err().unwrap();
        assert!(msg.contains("15 and 240"), "{msg}");
    }

    fn slab_json() -> String {
        "{\"version\":1,\"section\":{\"slab\":{\"h\":150}},\"fire\":\"iso834\",\"duration_min\":60}"
            .to_string()
    }

    fn time_it(label: &str, b: f64, h: f64, faces: [bool; 4], dur: u32) {
        let t = std::time::Instant::now();
        let s = run(&rect_json(b, h, faces, dur)).unwrap();
        eprintln!(
            "{label}: {:?}, frames = {} bytes",
            t.elapsed(),
            s.frames.len() * 4
        );
    }

    #[test]
    #[ignore]
    fn worst_case_timing() {
        time_it(
            "worst case 2000x2000 4 faces 240 min",
            2000.0,
            2000.0,
            [true; 4],
            240,
        );
    }

    #[test]
    #[ignore]
    fn default_beam_timing() {
        time_it("default beam 300x500 120 min", 300.0, 500.0, BEAM, 120);
    }

    /// Field of `section` after `steps` time steps, rounded to 3 decimals like the CLI CSV.
    fn rounded_field(section: &Section, mesh: &calcina_core::mesh::Mesh, steps: usize) -> Vec<f64> {
        let mut field = Vec::new();
        solve(
            mesh,
            &DEFAULT_CONCRETE,
            T_INITIAL,
            &section.boundaries(),
            DT,
            steps,
            |step, t| {
                if step == steps {
                    field = t
                        .iter()
                        .map(|v| format!("{v:.3}").parse().unwrap())
                        .collect();
                }
            },
        )
        .unwrap();
        field
    }

    fn flat_json<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
        let items: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
        format!("[{}]", items.join(","))
    }

    /// Regenerates the web test fixtures in `web/src/fixtures/`:
    ///
    /// - `core_iso500_60.json`: the core 500 °C isotherm of the 300 x 600 mm beam
    ///   (bottom, left, right exposed) after 60 min.
    /// - `core_tee_60.json`: a T section (bf 480, hf 160, bw 160, h 480 mm, default
    ///   exposures, cell 0.02 m) after 60 min: mesh, field, 500 °C isotherm and
    ///   `Mesh::interpolate` values at probe points (null outside the section).
    ///
    /// The fields are rounded to 3 decimals first, exactly like the CLI CSV
    /// (`cli_beam_nodes_60.csv`), so the web tests can feed the same numbers to the
    /// TypeScript port. Run with `pnpm fixture` (from `web/`) or
    /// `cargo test -p calcina-wasm write_web_fixtures -- --ignored`.
    #[test]
    #[ignore]
    fn write_web_fixtures() {
        const TEE_CELL: f64 = 0.02;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/fixtures/");

        let section = Section::rect(0.3, 0.6).unwrap();
        let mesh = section.mesh(CELL);
        let field = rounded_field(&section, &mesh, 120);
        let segs: Vec<String> = isotherm(&mesh, &field, ISO_LEVEL)
            .iter()
            .map(|[[x1, y1], [x2, y2]]| format!("[{x1},{y1},{x2},{y2}]"))
            .collect();
        let json = format!(
            "{{\"level\":{ISO_LEVEL},\"segments\":[{}]}}\n",
            segs.join(",")
        );
        std::fs::write(format!("{dir}core_iso500_60.json"), json).unwrap();

        let section = Section::tee(0.48, 0.16, 0.16, 0.48).unwrap();
        let mesh = section.mesh(TEE_CELL);
        let field = rounded_field(&section, &mesh, 120);
        let iso = isotherm(&mesh, &field, ISO_LEVEL);
        // Interior (web, flange, off-node), mesh edges, re-entrant corners, boundary,
        // the void under the flange, outside the bbox.
        let probes: [[f64; 2]; 21] = [
            [0.24, 0.1],
            [0.2137, 0.2371],
            [0.2713, 0.0613],
            [0.1, 0.4],
            [0.3917, 0.3711],
            [0.03, 0.45],
            [0.45, 0.33],
            [0.24, 0.4],
            [0.25, 0.25],
            [0.17, 0.35],
            [0.16, 0.32],
            [0.32, 0.32],
            [0.24, 0.0],
            [0.16, 0.2],
            [0.0, 0.48],
            [0.48, 0.48],
            [0.05, 0.1],
            [0.43, 0.2],
            [0.1, 0.31],
            [0.5, 0.5],
            [-0.01, 0.2],
        ];
        let points: Vec<String> = probes
            .iter()
            .map(|&[x, y]| {
                let t = mesh
                    .interpolate(&field, x, y)
                    .map_or("null".to_string(), |t| t.to_string());
                format!("{{\"x\":{x},\"y\":{y},\"t\":{t}}}")
            })
            .collect();
        let json = format!(
            "{{\"nodes\":{},\"triangles\":{},\"frame\":{},\"iso500\":{},\"points\":[{}]}}\n",
            flat_json(mesh.nodes.iter().flatten()),
            flat_json(mesh.triangles.iter().flatten()),
            flat_json(field.iter()),
            flat_json(iso.iter().flatten().flatten()),
            points.join(",")
        );
        std::fs::write(format!("{dir}core_tee_60.json"), json).unwrap();
    }
}
