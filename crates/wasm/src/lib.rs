//! WASM boundary for the web UI.
//!
//! [`run`] holds all the logic in plain Rust (testable natively); [`simulate`]
//! is a thin `wasm-bindgen` wrapper that turns errors into JS exceptions.
//! Lengths are in metres [m] unless a name says `_mm`, temperatures in °C.

use calcina_core::contour::isotherm;
use calcina_core::mechanics::{
    ThermalHistory,
    check::Analysis,
    comparison::{Comparison, ComparisonRequest},
};
use calcina_core::mesh::Mesh;
use calcina_core::project::{Fire, MAX_PARAMETRIC_MINUTES, Project, ProjectError};
use calcina_core::reinforcement::InputErrorKind;
use calcina_core::section::{
    DEFAULT_CONCRETE, DT, EMISSIVITY, Exposure, H_UNEXPOSED, Section, SectionError, T_AMBIENT,
    T_INITIAL,
};
use calcina_core::thermal2d::solve;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

/// Target mesh cell size [m]; the actual size is `b / round(b / CELL)`, so ≈10 mm.
const CELL: f64 = 0.01;
/// Isotherm level used for `d500` [°C].
const ISO_LEVEL: f64 = 500.0;
/// Largest mesh accepted [nodes]: the 2000 x 2000 mm rectangle at 10 mm cells, the largest
/// case allowed before M2.8 (about 51 s for 240 min, native release, measured 2026-12-10
/// with the ignored `worst_case_timing` test).
const MAX_NODES: usize = 40_401;
/// Nominal fire duration [min].
const DURATION_RANGE: std::ops::RangeInclusive<u32> = 15..=240;

/// A validation failure: a stable code and params for the UI, plus the English text.
struct Fail {
    code: &'static str,
    params: Value,
    msg: String,
}

fn fail(code: &'static str, params: Value, msg: impl ToString) -> Fail {
    Fail {
        code,
        params,
        msg: msg.to_string(),
    }
}

/// Exhaustive on purpose (no `_` arm): a new core variant must fail to compile here.
fn section_fail(e: SectionError) -> Fail {
    let params = match e {
        SectionError::NonFinite
        | SectionError::TooFewEdges
        | SectionError::NoFireEdge
        | SectionError::WebWiderThanFlange
        | SectionError::FlangesTooTall
        | SectionError::DetailTooSmall => json!({}),
        SectionError::NotOrthogonal { edge } => json!({ "edge": edge }),
        SectionError::SelfIntersecting { a, b } => json!({ "a": a, "b": b }),
        SectionError::InvalidDimension { name } => json!({ "name": name }),
    };
    let code = match e {
        SectionError::NonFinite => "non_finite",
        SectionError::TooFewEdges => "too_few_edges",
        SectionError::NotOrthogonal { .. } => "not_orthogonal",
        SectionError::SelfIntersecting { .. } => "self_intersecting",
        SectionError::NoFireEdge => "no_fire_edge",
        SectionError::InvalidDimension { .. } => "invalid_dimension",
        SectionError::WebWiderThanFlange => "web_wider_than_flange",
        SectionError::FlangesTooTall => "flanges_too_tall",
        SectionError::DetailTooSmall => "detail_too_small",
    };
    fail(code, params, e)
}

/// Exhaustive on purpose (no `_` arm), see [`section_fail`].
fn project_fail(e: ProjectError) -> Fail {
    match &e {
        ProjectError::Json(message) => fail("json", json!({ "message": message }), &e),
        ProjectError::UnsupportedVersion(version) => {
            fail("unsupported_version", json!({ "version": version }), &e)
        }
        ProjectError::ExposureCount { expected, got } => fail(
            "exposure_count",
            json!({ "expected": expected, "got": got }),
            &e,
        ),
        ProjectError::Section(s) => section_fail(*s),
        ProjectError::InvalidDuration => fail("invalid_duration", json!({}), &e),
        ProjectError::Mechanical(input) => {
            let code = match input.kind {
                InputErrorKind::InvalidValue => "mechanical_value",
                InputErrorKind::ConcreteStrength => "concrete_strength",
                InputErrorKind::OutsideSection => "reinforcement_outside",
                InputErrorKind::ClearSpacing => "reinforcement_spacing",
            };
            fail(code, json!({ "path": input.path }), &e)
        }
    }
}

/// Section and duration checks shared by [`run`] and [`inspect`]: the section (geometry,
/// exposure list), then the duration range. Then [`mesh_checked`] enforces the storage budget.
fn check(project: &Project) -> Result<Section, Fail> {
    let range = match project.fire {
        Fire::Parametric(_) => *DURATION_RANGE.start()..=MAX_PARAMETRIC_MINUTES,
        _ => DURATION_RANGE,
    };
    let section = project.section().map_err(project_fail)?;
    let got = project.duration_min;
    if !range.contains(&got) {
        return Err(fail(
            "duration_range",
            json!({ "min": range.start(), "max": range.end(), "got": got }),
            format!(
                "duration must be between {} and {} min, got {got}",
                range.start(),
                range.end()
            ),
        ));
    }
    Ok(section)
}

/// Bounding box [w, h] [m]; sections start at the origin.
fn bbox(section: &Section) -> (f64, f64) {
    let edges = section.edges();
    let max = |k: usize| edges.iter().map(|e| e.start[k]).fold(0.0, f64::max);
    (max(0), max(1))
}

/// Meshes the section, refusing absurd sizes before allocating anything.
fn mesh_checked(section: &Section, minutes: u32) -> Result<Mesh, Fail> {
    // Preserve the original storage budget, including the initial frame.
    let values = MAX_NODES * (*DURATION_RANGE.end() as usize + 1);
    let max = MAX_NODES.min(values / (minutes as usize + 1));
    // ponytail: cheap pre-check, not an upper bound (N_MIN adds lines in thin intervals).
    // The 4x margin covers those extra lines for the templates; a mesh that passes is
    // always judged by its true node count. The reported count is the estimate.
    let (w, h) = bbox(section);
    let est = (w / CELL + 1.0) * (h / CELL + 1.0);
    if est > 4.0 * MAX_NODES as f64 {
        return Err(too_many(est as u64, max)); // saturating cast
    }
    let mesh = section.mesh(CELL);
    if mesh.nodes.len() > max {
        return Err(too_many(mesh.nodes.len() as u64, max));
    }
    Ok(mesh)
}

fn too_many(nodes: u64, max: usize) -> Fail {
    fail(
        "too_many_nodes",
        json!({ "nodes": nodes, "max": max }),
        format!("section needs {nodes} nodes, the limit is {max}"),
    )
}

/// Exposure code: 0 = fire, 1 = ambient, 2 = adiabatic.
fn exposure_code(e: Exposure) -> u8 {
    match e {
        Exposure::Fire => 0,
        Exposure::Ambient => 1,
        Exposure::Adiabatic => 2,
    }
}

/// Result of [`inspect`]: validation outcome plus what the builder needs to draw.
#[wasm_bindgen]
pub struct Inspection {
    bar_positions: Vec<f64>,
    ok: bool,
    error_code: String,
    error_params: String,
    template_outline: Vec<f64>,
    template_exposure: Vec<u8>,
    nodes_count: u32,
    mesh_nodes: Vec<f64>,
    mesh_triangles: Vec<u32>,
}

#[wasm_bindgen]
impl Inspection {
    /// Bar centres in row order [m], as mechanical x, y and thermal sampling x.
    /// The sampling abscissa differs on slabs, whose thermal mesh is a strip.
    #[wasm_bindgen(getter)]
    pub fn bar_positions(&self) -> Vec<f64> {
        self.bar_positions.clone()
    }

    /// True when [`simulate`] would accept the project.
    #[wasm_bindgen(getter)]
    pub fn ok(&self) -> bool {
        self.ok
    }

    /// Stable snake_case failure code; empty when `ok`. Codes: `json`, `unsupported_version`,
    /// `exposure_count`, `invalid_duration`, `non_finite`, `too_few_edges`, `not_orthogonal`,
    /// `self_intersecting`, `no_fire_edge`, `invalid_dimension`, `web_wider_than_flange`,
    /// `flanges_too_tall`, `detail_too_small`, `duration_range`, `too_many_nodes`, `mechanical_value`,
    /// `concrete_strength`, `reinforcement_outside`, `reinforcement_spacing`.
    #[wasm_bindgen(getter)]
    pub fn error_code(&self) -> String {
        self.error_code.clone()
    }

    /// Small JSON object with the failure's parameters (`{}` when none).
    #[wasm_bindgen(getter)]
    pub fn error_params(&self) -> String {
        self.error_params.clone()
    }

    /// Raw template outline [m], flat `x, y, …` in template vertex order (the order the
    /// project's `exposure` list indexes). Empty when the template dimensions are invalid.
    #[wasm_bindgen(getter)]
    pub fn template_outline(&self) -> Vec<f64> {
        self.template_outline.clone()
    }

    /// Default exposure per raw template edge (0 = fire, 1 = ambient, 2 = adiabatic).
    #[wasm_bindgen(getter)]
    pub fn template_exposure(&self) -> Vec<u8> {
        self.template_exposure.clone()
    }

    /// Mesh node count: the real count when meshed (also when rejected for size), the
    /// pre-check estimate (same as `error_params.nodes`) when `too_many_nodes` rejects before
    /// meshing, 0 for any other failure. Saturates at `u32::MAX`.
    #[wasm_bindgen(getter)]
    pub fn nodes_count(&self) -> u32 {
        self.nodes_count
    }

    /// Mesh node coordinates [m], flat; only when `with_mesh` and `ok`.
    #[wasm_bindgen(getter)]
    pub fn mesh_nodes(&self) -> Vec<f64> {
        self.mesh_nodes.clone()
    }

    /// Mesh triangles, flat node ids; only when `with_mesh` and `ok`.
    #[wasm_bindgen(getter)]
    pub fn mesh_triangles(&self) -> Vec<u32> {
        self.mesh_triangles.clone()
    }
}

/// Validates a project JSON without solving (same rules and order as [`run`]); see [`Inspection`].
pub fn inspect_project(project_json: &str, with_mesh: bool) -> Inspection {
    let mut out = Inspection {
        bar_positions: vec![],
        ok: false,
        error_code: String::new(),
        error_params: "{}".into(),
        template_outline: vec![],
        template_exposure: vec![],
        nodes_count: 0,
        mesh_nodes: vec![],
        mesh_triangles: vec![],
    };
    let project = match Project::from_json(project_json) {
        Ok(p) => p,
        Err(e) => return failed(out, project_fail(e)),
    };
    if let Ok(edges) = project.section.template().edges() {
        out.template_outline = edges.iter().flat_map(|e| e.start).collect();
        out.template_exposure = edges.iter().map(|e| exposure_code(e.exposure)).collect();
    }
    let section = match check(&project) {
        Ok(s) => s,
        Err(f) => return failed(out, f),
    };
    let mesh = match mesh_checked(&section, project.duration_min) {
        Ok(m) => m,
        Err(f) => {
            if f.code == "too_many_nodes" {
                out.nodes_count = count(f.params["nodes"].as_u64().unwrap_or(0));
            }
            return failed(out, f);
        }
    };
    out.nodes_count = count(mesh.nodes.len() as u64);
    if project.reinforcement.is_some() {
        let bars = match project.longitudinal_bars() {
            Ok(bars) => bars,
            Err(e) => return failed(out, project_fail(e)),
        };
        out.bar_positions = bars
            .flat_map(|bar| [bar.xy[0], bar.xy[1], bar.thermal_xy[0]])
            .collect();
    }
    out.ok = true;
    if with_mesh {
        out.mesh_nodes = mesh.nodes.iter().flatten().copied().collect();
        out.mesh_triangles = mesh.triangles.iter().flatten().map(|&i| i as u32).collect();
    }
    out
}

fn count(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn failed(mut out: Inspection, f: Fail) -> Inspection {
    out.error_code = f.code.into();
    out.error_params = f.params.to_string();
    out
}

/// JS entry point: see [`inspect_project`]. Synchronous and cheap (no solve).
#[wasm_bindgen]
pub fn inspect(project_json: &str, with_mesh: bool) -> Inspection {
    inspect_project(project_json, with_mesh)
}

/// Thermal result retained by the worker. Only display copies use f32.
#[wasm_bindgen]
pub struct Simulation {
    mesh: Mesh,
    section: Section,
    fire: Fire,
    /// Duration [min].
    minutes: usize,
    /// Frame-major nodal temperatures [°C], including minute zero.
    frames: Vec<f64>,
    /// Isotherm depth [mm].
    d500: Vec<f32>,
}

impl Simulation {
    fn thermal_match(&self, input: &str) -> Result<Option<Project>, String> {
        let project = Project::from_json(input).map_err(|e| project_fail(e).msg)?;
        let section = check(&project).map_err(|f| f.msg)?;
        Ok((self.minutes == project.duration_min as usize
            && self.fire == project.fire
            && self.section == section)
            .then_some(project))
    }

    fn cached_project(&self, input: &str) -> Result<Project, String> {
        self.thermal_match(input)?
            .ok_or_else(|| "thermal inputs differ from cached simulation".into())
    }

    fn minute_frames(&self) -> Vec<&[f64]> {
        self.frames.chunks_exact(self.mesh.nodes.len()).collect()
    }

    fn check_json(&self, input: &str, ends: Option<&str>) -> Result<String, String> {
        let project = self.cached_project(input)?;
        let method = Analysis::new(&project, &self.mesh, ends)?;
        let frames = self.minute_frames();
        let result = method.check(&frames).map_err(|e| e.to_string())?;
        serde_json::to_string(&result).map_err(|e| e.to_string())
    }

    fn compare_json(&self, input: &str, request: &str) -> Result<String, String> {
        let project = self.cached_project(input)?;
        let request = ComparisonRequest::from_json(request)?;
        let frames = self.minute_frames();
        let comparison =
            Comparison::new(&project, &self.mesh, &frames).map_err(|e| e.to_string())?;
        request.execute(&comparison)
    }

    fn trace_json(&self, input: &str, minute: f64) -> Result<String, String> {
        if !(0.0..=self.minutes as f64).contains(&minute) || minute.fract() != 0.0 {
            return Err("trace minute must be an integer within the project duration".into());
        }
        let minute = minute as usize;
        let n = self.mesh.nodes.len();
        let frame = &self.frames[minute * n..(minute + 1) * n];
        let project = self.cached_project(input)?;
        let method = Analysis::new(&project, &self.mesh, None)?;
        let mut history = ThermalHistory::new(self.fire);
        if matches!(self.fire, Fire::Parametric(_)) {
            for earlier in self.frames[..minute * n].chunks_exact(n) {
                history.advance(earlier);
            }
        }
        let result = method
            .trace(minute, history.advance(frame))
            .map_err(|e| e.to_string())?;
        serde_json::to_string(&result).map_err(|e| e.to_string())
    }
}

#[wasm_bindgen]
impl Simulation {
    /// Whether this validated project can reuse the retained thermal result.
    #[wasm_bindgen(js_name = matchesThermalInputs)]
    pub fn matches_thermal_inputs(&self, project_json: &str) -> Result<bool, JsError> {
        self.thermal_match(project_json)
            .map(|p| p.is_some())
            .map_err(|e| JsError::new(&e))
    }

    /// Full mechanical curves and temperatures as JSON, without calculation steps.
    /// Optional JSON supplies independent anchorage fields [°C] by end and minute.
    pub fn check(
        &self,
        project_json: &str,
        end_fields_json: Option<String>,
    ) -> Result<String, JsError> {
        self.check_json(project_json, end_fields_json.as_deref())
            .map_err(|e| JsError::new(&e))
    }

    /// Compare projects, GFRP models or sweep values on the same f64 span frames.
    pub fn compare(&self, project_json: &str, request_json: &str) -> Result<String, JsError> {
        self.compare_json(project_json, request_json)
            .map_err(|e| JsError::new(&e))
    }

    /// Mechanical trace as JSON for a single integer minute [min].
    pub fn trace(&self, project_json: &str, minute: f64) -> Result<String, JsError> {
        self.trace_json(project_json, minute)
            .map_err(|e| JsError::new(&e))
    }

    /// Thermal report inputs as JSON, available even without reinforcement.
    /// Each T3 spans one grid cell. Report actual [min, max] spans [m] on
    /// each axis because flange and web intervals are discretized separately.
    pub fn thermal_metadata(&self) -> String {
        let spans = |axis: usize| {
            let mut range = [f64::INFINITY, 0.0_f64];
            for triangle in &self.mesh.triangles {
                let [a, b, c] = triangle.map(|i| self.mesh.nodes[i][axis]);
                let span = a.max(b).max(c) - a.min(b).min(c);
                range[0] = range[0].min(span);
                range[1] = range[1].max(span);
            }
            range
        };
        let mut metadata = json!({
            "initial_c": T_INITIAL,
            "ambient_c": T_AMBIENT,
            "unexposed_h_w_m2_k": H_UNEXPOSED,
            "emissivity": EMISSIVITY,
            "moisture_percent": DEFAULT_CONCRETE.moisture,
            "density_20_kg_m3": DEFAULT_CONCRETE.rho_20,
            "conductivity": "ec2_lower_limit",
            "time_step_s": DT,
            "target_cell_m": CELL,
            "cell_x_range_m": spans(0),
            "cell_y_range_m": spans(1),
            "node_count": self.mesh.nodes.len(),
            "triangle_count": self.mesh.triangles.len(),
        });
        if let Value::Object(trace) = self.fire.thermal_trace(self.minutes as u32) {
            metadata.as_object_mut().unwrap().extend(trace);
        }
        metadata.to_string()
    }

    /// Node coordinates [m], flat `x0, y0, x1, y1, …` (node `k` is `nodes[2k..2k+2]`).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> Vec<f64> {
        self.mesh.nodes.iter().flatten().copied().collect()
    }

    /// Triangle connectivity, flat node ids, 3 per triangle (counter-clockwise).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn triangles(&self) -> Vec<u32> {
        self.mesh
            .triangles
            .iter()
            .flatten()
            .map(|&i| i as u32)
            .collect()
    }

    /// Section vertices [m] in edge order, flat `x, y, …` (closed implicitly).
    ///
    /// Each call copies the buffer into a new JS typed array: call it once from JS
    /// and keep the result.
    #[wasm_bindgen(getter)]
    pub fn outline(&self) -> Vec<f64> {
        self.section.edges().iter().flat_map(|e| e.start).collect()
    }

    /// Exposure per outline edge, same order as `outline` (0 = fire, 1 = ambient,
    /// 2 = adiabatic).
    #[wasm_bindgen(getter)]
    pub fn exposure(&self) -> Vec<u8> {
        self.section
            .edges()
            .iter()
            .map(|e| exposure_code(e.exposure))
            .collect()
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
        self.frames.iter().map(|&t| t as f32).collect()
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
/// The solver accepts v1 through v4 projects, meshed with cells of ≈10 mm
/// ([`CELL`]); EN 1992-1-2 concrete (u = 1.5 %, 2300 kg/m³ at 20 °C, lower-limit
/// conductivity), initial 20 °C. Fire edges: h = 25 for nominal fires or 35 W/(m²·K) for parametric fires, ε = 0.7;
/// ambient edges: 20 °C with h = 4 W/(m²·K) and ε = 0.7 (convection plus radiation,
/// Picard iteration). Time step 30 s, `duration_min` in 15..=240 (480 for parametric fires); one frame per minute
/// plus the initial one. The mesh must have at most [`MAX_NODES`] nodes and fit 241 × [`MAX_NODES`] stored values.
///
/// `d500[m]` [mm] is the depth of the 500 °C isotherm on the axis x = bbox_width / 2
/// (for a T or I section, the web centre line), measured from y = 0 (minimum y over
/// the crossings of the axis). It is NaN when no fire edge lies on y = 0 or the
/// isotherm does not cross the axis.
pub fn run(project_json: &str) -> Result<Simulation, String> {
    let project = Project::from_json(project_json).map_err(|e| project_fail(e).msg)?;
    let section = check(&project).map_err(|f| f.msg)?;
    let duration_min = project.duration_min;
    let mesh = mesh_checked(&section, project.duration_min).map_err(|f| f.msg)?;
    let edges = section.edges();
    let (w, _) = bbox(&section);
    let bcs = section.boundaries_for(project.fire.gas());
    // Fire on the y = 0 face: the only case where "depth from y = 0" means anything.
    let bottom_fire = (0..edges.len()).any(|i| {
        let (a, b) = (edges[i], edges[(i + 1) % edges.len()]);
        a.exposure == Exposure::Fire && a.start[1] == 0.0 && b.start[1] == 0.0
    });

    let minutes = duration_min as usize;
    let n_nodes = mesh.nodes.len();
    let mut frames: Vec<f64> = Vec::with_capacity((minutes + 1) * n_nodes);
    let mut d500: Vec<f32> = Vec::with_capacity(minutes + 1);

    let mut record = |field: &[f64]| {
        frames.extend_from_slice(field);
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
        mesh,
        section,
        fire: project.fire,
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
        s.mesh.nodes.len()
    }

    #[test]
    fn parametric_duration_and_frame_budget_apply_before_solving() {
        let mut p: Value = serde_json::from_str(include_str!(
            "../../../docs/examples/parametric-sx042a.json"
        ))
        .unwrap();
        p["duration_min"] = json!(481);
        let inspect = |p: &Value| inspect_project(&p.to_string(), false);
        assert_eq!(inspect(&p).error_code, "duration_range");
        assert!(run(&p.to_string()).is_err_and(|e| e.contains("480")));
        p["duration_min"] = json!(480);
        assert!(inspect(&p).ok);
        p["section"] = json!({"rect":{"b":1500,"h":1500}});
        let denied = inspect(&p);
        assert_eq!(denied.error_code, "too_many_nodes");
        let params: Value = serde_json::from_str(&denied.error_params).unwrap();
        assert_eq!(params["max"], 40401 * 241 / 481);
        assert!(run(&p.to_string()).is_err_and(|e| e.contains("nodes")));
        p["duration_min"] = json!(240);
        assert!(inspect(&p).ok);
    }

    #[test]
    fn cooling_traces_use_only_the_history_up_to_the_requested_minute() {
        use calcina_core::mechanics::check::Mechanics;
        let input = include_str!("../../../docs/examples/parametric-beam.json");
        let p = Project::from_json(input).unwrap();
        let sim = run(input).unwrap();
        let metadata: Value = serde_json::from_str(&sim.thermal_metadata()).unwrap();
        for (key, value) in p.fire.thermal_trace(p.duration_min).as_object().unwrap() {
            assert_eq!(&metadata[key], value);
        }
        assert_eq!(metadata["exposed_h_w_m2_k"], 35.);
        let method = Mechanics::new(&p, &sim.mesh).unwrap();
        let frames = sim.minute_frames();
        let expected = method.check(&frames).unwrap();
        let results: Value = serde_json::from_str(&sim.check_json(input, None).unwrap()).unwrap();
        assert_eq!(results, json!(expected));
        let mut history = ThermalHistory::new(p.fire);
        let mut traces = Vec::new();
        for (minute, frame) in frames.iter().enumerate() {
            let field = history.advance(frame);
            if [0, 10, 20, 75, 240].contains(&minute) {
                traces.push((minute, json!(method.trace(minute, field).unwrap())));
            }
        }
        for (minute, expected) in traces.into_iter().rev() {
            let actual: Value =
                serde_json::from_str(&sim.trace_json(input, minute as f64).unwrap()).unwrap();
            assert_eq!(actual, expected);
            assert_eq!(actual.get("zones"), Some(&Value::Null));
            assert_eq!(actual["zones_error"], "zones_standard_fire_only");
        }
    }

    #[test]
    fn upgraded_projects_share_the_cache_only_with_matching_fire() {
        let legacy = rect_json(300.0, 500.0, BEAM, 15);
        let simulation = run(&legacy).unwrap();
        let upgraded = Project::from_json(&legacy).unwrap().to_json();
        assert!(simulation.thermal_match(&upgraded).unwrap().is_some());
        let astm = upgraded.replace("iso834", "astm_e119");
        assert!(simulation.thermal_match(&astm).unwrap().is_none());
        assert!(
            simulation
                .compare_json(&astm, r#"{"kind":"models"}"#)
                .is_err()
        );
        assert_eq!(
            inspect_project(r#"{"version":5}"#, false).error_code,
            "unsupported_version"
        );
    }

    #[test]
    fn thermal_metadata_uses_actual_mesh_without_reinforcement() {
        let s = run(&rect_json(303.0, 500.0, BEAM, 15)).unwrap();
        let data: Value = serde_json::from_str(&s.thermal_metadata()).unwrap();
        assert_eq!(data["fire"], "iso834");
        assert_eq!(data["gas_c"].as_array().unwrap().len(), 16);
        assert_eq!(data["gas_c"][0], 20.0);
        assert_eq!(data["node_count"], 31 * 51);
        assert_eq!(data["triangle_count"], 2 * 30 * 50);
        assert_eq!(data["time_step_s"], DT);
        assert_eq!(data["target_cell_m"], CELL);
        for i in 0..2 {
            assert!((data["cell_x_range_m"][i].as_f64().unwrap() - 0.0101).abs() < 1e-12);
            assert!((data["cell_y_range_m"][i].as_f64().unwrap() - 0.0100).abs() < 1e-12);
        }
    }

    #[test]
    fn frame_count_and_initial_frame() {
        let s = beam(120);
        let n = n_nodes(&s);
        assert_eq!(n, 31 * 51);
        assert_eq!(s.minutes, 120);
        assert_eq!(s.frames.len(), 121 * n);
        assert!(s.frames[..n].iter().all(|&t| t == 20.0));
        assert_eq!(s.outline(), [0.0, 0.0, 0.3, 0.0, 0.3, 0.5, 0.0, 0.5]);
    }

    fn contour_area(rings: &Value) -> f64 {
        let rings: Vec<Vec<[f64; 2]>> = serde_json::from_value(rings.clone()).unwrap();
        rings
            .iter()
            .flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)))
            .map(|(p, q)| (p[0] * q[1] - p[1] * q[0]) / 2.0)
            .sum()
    }

    #[test]
    fn report_evidence_explains_the_selected_result() {
        let input = include_str!("../../../docs/examples/reinforced.json");
        let s = run(input).unwrap();
        let trace: Value = serde_json::from_str(&s.trace_json(input, 60.0).unwrap()).unwrap();
        for method in ["isotherm500", "zones"] {
            for direction in trace[method].as_array().unwrap() {
                let steps = direction["steps"].as_array().unwrap();
                let step = |key: &str| steps.iter().find(|s| s["quantity"] == key).unwrap();
                for (rings, area) in [
                    ("retained_contours_m", "retained_concrete_area"),
                    ("compression_contours_m", "compression_block_area"),
                ] {
                    assert!(
                        (contour_area(&direction[rings]) - step(area)["value"].as_f64().unwrap())
                            .abs()
                            < 1e-12
                    );
                }
                let c = &direction["convergence"];
                let iterations = c["iterations"].as_u64().unwrap();
                assert!((1..=c["max_iterations"].as_u64().unwrap()).contains(&iterations));
                let depth = step("neutral_axis_depth")["value"].as_f64().unwrap();
                let [lo, hi]: [f64; 2] =
                    serde_json::from_value(c["initial_depth_m"].clone()).unwrap();
                assert!(lo < depth && depth <= hi);
                let residual = step("force_residual")["inputs"][0]["value"]
                    .as_f64()
                    .unwrap();
                assert!(residual <= c["relative_tolerance"].as_f64().unwrap());
                for key in [
                    "steel_strength_factor",
                    "steel_modulus_factor",
                    "zone_concrete_factor",
                    "zone_reference_concrete_factor",
                ] {
                    if method == "zones" || key.starts_with("steel") {
                        assert_eq!(step(key)["interpolation"]["value"], step(key)["value"]);
                    }
                }
            }
        }
        let leg = trace["shear"]["directions"][0]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["quantity"] == "leg_contribution")
            .unwrap();
        let ks = leg["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["quantity"] == "k_s")
            .unwrap();
        assert_eq!(leg["interpolation"]["value"], ks["value"]);
    }

    #[test]
    fn hybrid_json_matches_aci_and_comparisons_on_retained_frames() {
        use calcina_core::mechanics::{
            Bending,
            aci_flexure::AciFlexure,
            comparison::{Parameter, Row},
            shear::Shear,
        };
        let mut file: Value =
            serde_json::from_str(include_str!("../../../docs/examples/hybrid-astm.json")).unwrap();
        file["actions"] = json!({"m_ed_fi_knm":150,"v_ed_fi_kn":75});
        let input = file.to_string();
        assert!(inspect_project(&input, true).ok);
        let simulation = run(&input).unwrap();
        let project = Project::from_json(&input).unwrap();
        let mesh = &simulation.mesh;
        let frames: Vec<_> = simulation.frames.chunks_exact(mesh.nodes.len()).collect();
        let flexure = AciFlexure::new(&project, mesh).unwrap();
        let shear = Shear::aci(&project, mesh).unwrap();
        let curves: Value =
            serde_json::from_str(&simulation.check_json(&input, None).unwrap()).unwrap();
        assert_eq!(curves["flexure"], json!(flexure.series(&frames).unwrap()));
        assert_eq!(curves["shear"], json!(shear.series(&frames).unwrap()));
        assert_eq!(curves["anchorage"]["bottom"][0]["status"], "unevaluated");
        let trace: Value =
            serde_json::from_str(&simulation.trace_json(&input, 43.0).unwrap()).unwrap();
        for (i, direction) in [Bending::Sagging, Bending::Hogging].into_iter().enumerate() {
            assert_eq!(
                trace["aci"][i],
                json!(flexure.trace(43, frames[43], direction).unwrap())
            );
        }
        assert_eq!(trace["shear"], json!(shear.trace(43, frames[43]).unwrap()));
        let core = Comparison::new(&project, mesh, &frames).unwrap();
        let compare = |request: Value| -> Value {
            serde_json::from_str(
                &simulation
                    .compare_json(&input, &request.to_string())
                    .unwrap(),
            )
            .unwrap()
        };
        assert_eq!(
            compare(json!({"kind":"models"})),
            json!(core.models().unwrap())
        );
        let mut b = file.clone();
        b["actions"]["m_ed_fi_knm"] = (-50).into();
        let alternative = Project::from_json(&b.to_string()).unwrap();
        assert_eq!(
            compare(json!({"kind":"variants","project":b})),
            json!(core.variants(&alternative).unwrap())
        );
        let values = [3., 2.5, 4., 3.];
        let points = compare(
            json!({"kind":"sweep","parameter":"n","face":"bottom","row":0,"values":values}),
        );
        for (i, point) in core
            .sweep(Parameter::BarCount(Row::Bottom(0)), &values)
            .into_iter()
            .enumerate()
        {
            let expected = match point.result {
                Ok(times) => json!({"value":point.value,"times":times,"error":null}),
                Err(e) => json!({"value":point.value,"times":null,"error":e.to_string()}),
            };
            assert_eq!(points[i], expected);
        }
    }

    #[test]
    fn mechanical_json_matches_core_methods_on_cached_frames() {
        use calcina_core::mechanics::{
            Bending, isotherm500::Isotherm500, shear::Shear, zones::ZoneMethod,
        };
        let simulation = beam(15);
        let input = json!({
            "version":2,"section":{"rect":{"b":300,"h":500}},"duration_min":15,"fire":"iso834",
            "reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":40}],
                "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":20}},
            "actions":{"m_ed_fi_knm":50,"v_ed_fi_kn":25}
        })
        .to_string();
        let project = Project::from_json(&input).unwrap();
        let mesh = &simulation.mesh;
        let frames: Vec<_> = simulation.frames.chunks_exact(mesh.nodes.len()).collect();
        let iso = Isotherm500::new(&project, mesh).unwrap();
        let zones = ZoneMethod::new(&project, mesh).unwrap();
        let shear = Shear::new(&project, mesh).unwrap();
        let curves: Value =
            serde_json::from_str(&simulation.check_json(&input, None).unwrap()).unwrap();
        assert_eq!(curves["isotherm500"], json!(iso.series(&frames).unwrap()));
        assert_eq!(curves["zones"], json!(zones.series(&frames).unwrap()));
        assert_eq!(curves["shear"], json!(shear.series(&frames).unwrap()));
        for m in [0, 7, 15] {
            let t = frames[m];
            let trace: Value =
                serde_json::from_str(&simulation.trace_json(&input, m as f64).unwrap()).unwrap();
            for (i, bending) in [Bending::Sagging, Bending::Hogging].into_iter().enumerate() {
                assert_eq!(
                    trace["isotherm500"][i],
                    json!(iso.trace(m, t, bending).unwrap())
                );
                assert_eq!(
                    trace["zones"][i],
                    json!(zones.trace(m, t, bending).unwrap())
                );
            }
            assert_eq!(trace["shear"], json!(shear.trace(m, t).unwrap()));
            for (i, bar) in project.longitudinal_bars().unwrap().enumerate() {
                let [x, y] = bar.thermal_xy;
                assert_eq!(
                    curves["bar_temperatures_c"][m][i],
                    json!(mesh.interpolate(t, x, y).unwrap())
                );
            }
        }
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
        let display = s.frames();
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
                    assert_eq!(&s.frames[m * n..(m + 1) * n], field, "minute {m}");
                    assert_eq!(display[m * n..(m + 1) * n], want[..], "minute {m}");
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
        assert_eq!(s.nodes(), nodes);
        assert_eq!(s.triangles(), tris);
        assert_eq!(s.frames.len(), 16 * mesh.nodes.len());
        assert_eq!(s.outline().len(), 2 * 8);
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

    /// Failure code and parsed params of `inspect` for `json`.
    fn code(json: &str) -> (String, Value) {
        let i = inspect_project(json, false);
        assert!(!i.ok, "{json} should fail");
        (i.error_code, serde_json::from_str(&i.error_params).unwrap())
    }

    fn proj(section: &str, extra: &str, dur: u32) -> String {
        format!(
            "{{\"version\":1,\"section\":{section}{extra},\"fire\":\"iso834\",\"duration_min\":{dur}}}"
        )
    }

    #[test]
    fn invalid_inputs_err() {
        let all = [true; 4];
        let off = [false; 4];
        let bad = [
            ("bad json", "not json".to_string()),
            ("duration < 15", rect_json(300.0, 500.0, all, 10)),
            ("duration > 240", rect_json(300.0, 500.0, all, 300)),
            ("no fire edge", rect_json(300.0, 500.0, off, 60)),
            ("too many nodes", rect_json(2100.0, 2000.0, all, 60)),
        ];
        for (name, json) in bad {
            assert!(run(&json).is_err(), "{name} should fail");
        }
        let msg = run(&rect_json(300.0, 500.0, all, 10)).err().unwrap();
        assert!(msg.contains("15 and 240"), "{msg}");
    }

    #[test]
    fn slab_runs() {
        let s = run(&proj("{\"slab\":{\"h\":200}}", "", 15)).unwrap();
        assert_exposure_from_geometry(&s);
        assert_eq!(s.exposure(), [0, 2, 1, 2]);
    }

    /// Each edge's exposure follows from where it lies: the horizontal edge at the top
    /// (y = max) is ambient, vertical edges on the bbox sides (x = 0 or max) are adiabatic
    /// (symmetry planes), everything else is fire.
    fn assert_exposure_from_geometry(s: &Simulation) {
        let outline = s.outline();
        let exposure = s.exposure();
        let n = exposure.len();
        assert_eq!(n * 2, outline.len());
        let pt = |i: usize| (outline[2 * (i % n)], outline[2 * (i % n) + 1]);
        let (w, h) = (
            outline.iter().step_by(2).copied().fold(0.0, f64::max),
            outline
                .iter()
                .skip(1)
                .step_by(2)
                .copied()
                .fold(0.0, f64::max),
        );
        let eq = |a: f64, b: f64| (a - b).abs() < 1e-9;
        for (i, &got) in exposure.iter().enumerate() {
            let (a, b) = (pt(i), pt(i + 1));
            let want = if eq(a.1, h) && eq(b.1, h) {
                1
            } else if eq(a.0, b.0) && (eq(a.0, 0.0) || eq(a.0, w)) {
                2
            } else {
                0
            };
            assert_eq!(got, want, "edge {i}: {a:?} -> {b:?}");
        }
    }

    #[test]
    fn error_codes() {
        let rect = "{\"rect\":{\"b\":300,\"h\":500}}";
        let tee = |bf, hf, bw, h| {
            format!("{{\"tee\":{{\"bf\":{bf},\"hf\":{hf},\"bw\":{bw},\"h\":{h}}}}}")
        };
        let cases: Vec<(&str, String, Value)> = vec![
            ("json", "not json".into(), Value::Null),
            (
                "unsupported_version",
                proj(rect, "", 60).replace("\"version\":1", "\"version\":5"),
                json!({"version": 5}),
            ),
            (
                "exposure_count",
                proj(rect, ",\"exposure\":[\"fire\"]", 60),
                json!({"expected": 4, "got": 1}),
            ),
            ("invalid_duration", proj(rect, "", 0), json!({})),
            (
                "no_fire_edge",
                rect_json(300.0, 500.0, [false; 4], 60),
                json!({}),
            ),
            (
                "invalid_dimension",
                proj("{\"rect\":{\"b\":0,\"h\":500}}", "", 60),
                json!({"name": "b"}),
            ),
            (
                "web_wider_than_flange",
                proj(&tee(100, 50, 200, 400), "", 60),
                json!({}),
            ),
            (
                "flanges_too_tall",
                proj(&tee(300, 500, 100, 400), "", 60),
                json!({}),
            ),
            (
                "duration_range",
                rect_json(300.0, 500.0, [true; 4], 10),
                json!({"min": 15, "max": 240, "got": 10}),
            ),
            (
                "too_many_nodes",
                rect_json(2100.0, 2000.0, [true; 4], 60),
                json!({"nodes": 42_411, "max": 40_401}),
            ),
        ];
        for (want, json, params) in cases {
            let (got, p) = code(&json);
            assert_eq!(got, want);
            if want == "json" {
                assert!(p["message"].is_string());
            } else {
                assert_eq!(p, params, "{want}");
            }
        }
    }

    #[test]
    fn unreachable_section_errors_map() {
        // All 9 variants, checked directly (some are unreachable from JSON: no NaN, orthogonal templates).
        for (e, code, params) in [
            (SectionError::NonFinite, "non_finite", json!({})),
            (SectionError::TooFewEdges, "too_few_edges", json!({})),
            (
                SectionError::NotOrthogonal { edge: 3 },
                "not_orthogonal",
                json!({"edge": 3}),
            ),
            (
                SectionError::SelfIntersecting { a: 2, b: 5 },
                "self_intersecting",
                json!({"a": 2, "b": 5}),
            ),
            (SectionError::NoFireEdge, "no_fire_edge", json!({})),
            (
                SectionError::InvalidDimension { name: "bf" },
                "invalid_dimension",
                json!({"name": "bf"}),
            ),
            (
                SectionError::WebWiderThanFlange,
                "web_wider_than_flange",
                json!({}),
            ),
            (SectionError::FlangesTooTall, "flanges_too_tall", json!({})),
            (SectionError::DetailTooSmall, "detail_too_small", json!({})),
        ] {
            let f = section_fail(e);
            assert_eq!((f.code, f.params), (code, params));
        }
    }

    #[test]
    fn tiny_sections_and_slivers_never_panic_or_stay_cold() {
        let rect = |b: f64, h: f64| format!("{{\"rect\":{{\"b\":{b:e},\"h\":{h:e}}}}}");
        let tee = |bf: f64, hf: f64, bw: f64, h: f64| {
            format!("{{\"tee\":{{\"bf\":{bf:e},\"hf\":{hf:e},\"bw\":{bw:e},\"h\":{h:e}}}}}")
        };
        let i_beam = |bft: f64, hft: f64, bw: f64, bfb: f64, hfb: f64, h: f64| {
            format!(
                "{{\"i_beam\":{{\"bft\":{bft:e},\"hft\":{hft:e},\"bw\":{bw:e},\"bfb\":{bfb:e},\"hfb\":{hfb:e},\"h\":{h:e}}}}}"
            )
        };
        let mut sections = Vec::new();
        // Whole sections of size `s` [mm].
        for s in [1.0, 1e-3, 1e-6, 1e-14, 1e-16, 1e-24, 1e-96, 1e-160, 1e-300] {
            sections.push(rect(s, s));
            sections.push(format!("{{\"slab\":{{\"h\":{s:e}}}}}"));
            sections.push(tee(3.0 * s, s, s, 3.0 * s));
            sections.push(i_beam(3.0 * s, s, s, 3.0 * s, s, 3.0 * s));
        }
        // Slivers `d` [mm] in normal-size sections: bf-bw, h-hf, hf, bft-bfb.
        for d in [1e-9, 1e-13] {
            sections.push(tee(100.0, 20.0, 100.0 - d, 100.0));
            sections.push(tee(100.0, 100.0 - d, 50.0, 100.0));
            sections.push(tee(100.0, d, 50.0, 100.0));
            sections.push(i_beam(100.0 + d, 20.0, 50.0, 100.0, 20.0, 100.0));
        }
        for section in sections {
            let json = proj(&section, "", 15);
            if !inspect_project(&json, false).ok {
                assert_eq!(code(&json).0, "detail_too_small", "{section}");
                continue;
            }
            let s = run(&json).unwrap_or_else(|e| panic!("{section}: {e}"));
            let peak = s.frames().into_iter().fold(0.0, f32::max);
            assert!(peak > 400.0, "{section}: peak {peak}");
        }
    }

    #[test]
    fn huge_section_rejected_without_meshing() {
        let json = rect_json(1e9, 1e9, [true; 4], 60);
        let (c, p) = code(&json);
        assert_eq!(c, "too_many_nodes");
        assert!(p["nodes"].as_u64().unwrap() > u64::from(u32::MAX), "{p}");
        let i = inspect_project(&json, false);
        assert_eq!(i.nodes_count, u32::MAX);
    }

    #[test]
    fn inspect_ok_per_template() {
        let jsons = [
            rect_json(300.0, 500.0, BEAM, 60),
            slab_json(),
            TEE.to_string(),
            proj(
                "{\"i_beam\":{\"bft\":300,\"hft\":100,\"bw\":100,\"bfb\":300,\"hfb\":100,\"h\":500}}",
                "",
                60,
            ),
        ];
        for json in jsons {
            let i = inspect_project(&json, false);
            assert!(i.ok, "{json}: {}", i.error_code);
            assert_eq!(i.error_code, "");
            assert_eq!(i.error_params, "{}");
            assert_eq!(i.template_outline.len() / 2, i.template_exposure.len());
            let want = Project::from_json(&json)
                .unwrap()
                .section()
                .unwrap()
                .mesh(CELL);
            assert_eq!(usize::try_from(i.nodes_count).unwrap(), want.nodes.len());
            assert!(i.mesh_nodes.is_empty() && i.mesh_triangles.is_empty());
            let m = inspect_project(&json, true);
            assert_eq!(m.mesh_nodes.len(), 2 * want.nodes.len());
            assert_eq!(m.mesh_triangles.len(), 3 * want.triangles.len());
        }
    }

    #[test]
    fn inspect_keeps_template_when_no_fire_edge() {
        let i = inspect_project(&rect_json(300.0, 500.0, [false; 4], 60), true);
        assert_eq!(i.error_code, "no_fire_edge");
        assert_eq!(i.template_outline, [0.0, 0.0, 0.3, 0.0, 0.3, 0.5, 0.0, 0.5]);
        // Template defaults, not the project's all-ambient list.
        assert_eq!(i.template_exposure, [0, 0, 1, 0]);
        assert_eq!(i.nodes_count, 0);
        assert!(i.mesh_nodes.is_empty());
    }

    #[test]
    fn inspect_template_empty_when_dimensions_invalid() {
        let i = inspect_project(&proj("{\"rect\":{\"b\":0,\"h\":500}}", "", 60), false);
        assert!(i.template_outline.is_empty() && i.template_exposure.is_empty());
    }

    #[test]
    fn tee_exposure_matches_section_edges() {
        let s = run(TEE).unwrap();
        let section = Project::from_json(TEE).unwrap().section().unwrap();
        let want: Vec<u8> = section
            .edges()
            .iter()
            .map(|e| exposure_code(e.exposure))
            .collect();
        assert_eq!(s.exposure(), want);
        assert_exposure_from_geometry(&s);
        assert_eq!(s.exposure(), [0, 0, 0, 2, 1, 2, 0, 0]);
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
            size_of_val(s.frames.as_slice())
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
    fn inspect_timing() {
        for (label, json) in [
            ("default beam", rect_json(300.0, 500.0, BEAM, 120)),
            ("2000x2000", rect_json(2000.0, 2000.0, [true; 4], 240)),
        ] {
            let t = std::time::Instant::now();
            let i = inspect_project(&json, false);
            eprintln!(
                "inspect {label}: {:?}, nodes = {}",
                t.elapsed(),
                i.nodes_count
            );
            let t = std::time::Instant::now();
            inspect_project(&json, true);
            eprintln!("inspect {label} with mesh: {:?}", t.elapsed());
        }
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
