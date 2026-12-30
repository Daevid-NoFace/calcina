//! End-to-end tests of `calcina --project`: same results as the flags path, the same
//! numbers as the core solver, and readable errors.

use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::thermal2d::solve;
use std::path::PathBuf;
use std::process::{Command, Output};

const TEE: &str = include_str!("../../../docs/examples/tee.json");
const TEE_WEB: &str = include_str!("../../../docs/examples/tee-web.json");
const HYBRID: &str = include_str!("../../../docs/examples/hybrid-astm.json");

fn calcina(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_calcina"))
        .args(args)
        .output()
        .unwrap()
}

/// Temp file removed on drop, so failing tests do not leak files.
struct Tmp(PathBuf);

impl Tmp {
    fn s(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Unique temp path for this process and test.
fn tmp(name: &str) -> Tmp {
    Tmp(std::env::temp_dir().join(format!("calcina_proj_{name}_{}", std::process::id())))
}

fn write_project(name: &str, json: &str) -> Tmp {
    let p = tmp(&format!("{name}.json"));
    std::fs::write(&p.0, json).unwrap();
    p
}

/// Runs the binary with `--out`; returns the whole CSV text.
fn csv(name: &str, args: &[&str]) -> String {
    let out_path = tmp(&format!("{name}.csv"));
    let mut full = args.to_vec();
    full.extend(["--out", out_path.s()]);
    let out = calcina(&full);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::read_to_string(&out_path.0).unwrap()
}

fn data_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.starts_with('#')).collect()
}

/// Stderr of a failed run.
fn failure(args: &[&str]) -> String {
    let out = calcina(args);
    assert!(!out.status.success(), "{args:?}");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(err.starts_with("error:"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    err
}

#[test]
fn project_rect_equals_flags() {
    let json = r#"{"version":1,"section":{"rect":{"b":300,"h":600}},
        "exposure":["fire","fire","ambient","fire"],"fire":"iso834","duration_min":10}"#;
    let path = write_project("rect", json);
    let p = csv("rect_p", &["--project", path.s(), "--cell", "20"]);
    let f = csv(
        "rect_f",
        &[
            "--b",
            "300",
            "--h",
            "600",
            "--fire",
            "bottom,left,right",
            "--minutes",
            "10",
            "--cell",
            "20",
        ],
    );
    assert_eq!(data_lines(&p), data_lines(&f));
    assert!(
        p.contains("0,0 fire; 300,0 fire; 300,600 ambient; 0,600 fire"),
        "{p}"
    );
}

/// Final-minute CSV rows (`<minutes>,x,y,T,Tmax`, mm) of an in-process core run of `json`.
fn core_final_rows(json: &str, cell_m: f64, minutes: u32) -> Vec<String> {
    let project = Project::from_json(json).unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(cell_m);
    let steps = (f64::from(minutes) * 60.0 / DT).round() as usize;
    let mut last = Vec::new();
    let sol = solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(project.fire.gas()),
        DT,
        steps,
        |n, t| {
            if n == steps {
                last = t.to_vec();
            }
        },
    )
    .unwrap();
    mesh.nodes
        .iter()
        .zip(last.iter().zip(&sol.t_max))
        .map(|(n, (t, tm))| {
            format!(
                "{minutes},{:.3},{:.3},{t:.3},{tm:.3}",
                n[0] * 1000.0,
                n[1] * 1000.0
            )
        })
        .collect()
}

fn assert_tail_equals(text: &str, expected: &[String]) {
    let rows = data_lines(text);
    assert!(
        rows.len() >= expected.len(),
        "CSV has {} data rows, expected at least {}",
        rows.len(),
        expected.len()
    );
    let tail = &rows[rows.len() - expected.len()..];
    assert_eq!(
        tail,
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
}

#[test]
fn project_tee_equals_core() {
    let json = TEE.replace("120", "10");
    let path = write_project("tee", &json);
    let text = csv("tee", &["--project", path.s(), "--cell", "40"]);
    assert_tail_equals(&text, &core_final_rows(&json, 0.04, 10));
    assert!(text.contains("# section: tee bf = 480 mm, hf = 160 mm, bw = 160 mm, h = 480 mm"));
}

/// The file the web app saves (painted exposure in raw template order) runs in the CLI.
#[test]
fn project_tee_web_equals_core() {
    let path = write_project("tee_web", TEE_WEB);
    let text = csv(
        "tee_web",
        &["--project", path.s(), "--cell", "20", "--every", "60"],
    );
    assert_tail_equals(&text, &core_final_rows(TEE_WEB, 0.02, 60));
}

#[test]
fn v2_validates_reinforcement_and_keeps_thermal_output() {
    let legacy = TEE.replace("120", "5");
    let current = legacy.replace(
        "\"version\": 1",
        r#""version":2,"reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":35}]}"#,
    );
    let run = |name, json| {
        let path = write_project(name, json);
        csv(
            name,
            &["--project", path.s(), "--cell", "40", "--every", "5"],
        )
    };
    let v2 = run("tee_v2", &current);
    let v1 = run("tee_v1", &legacy);
    assert_eq!(data_lines(&v2), data_lines(&v1));

    let invalid = write_project("err_spacing", &current.replace("\"n\":3", "\"n\":4"));
    let err = failure(&["--project", invalid.s()]);
    assert!(
        err.contains("reinforcement.bottom[0]: clear spacing"),
        "{err}"
    );
}

#[test]
fn project_errors() {
    let tee = write_project("err_tee", TEE);
    let tee_s = tee.s();
    let err = failure(&["--project", tee_s, "--points", "50,100"]);
    assert!(err.contains("outside the section"), "{err}");

    let short = write_project("err_short", &TEE.replace("120", "3"));
    let err = failure(&["--project", short.s()]);
    assert!(
        err.contains("--every") && err.contains("duration_min"),
        "{err}"
    );

    let bad = write_project("err_json", "{");
    let err = failure(&["--project", bad.s()]);
    assert!(err.contains("invalid project file"), "{err}");

    let parametric = write_project(
        "parametric",
        &include_str!("../../../docs/examples/parametric-sx042a.json").replace("180", "481"),
    );
    let err = failure(&["--project", parametric.s()]);
    assert!(err.contains("at most 480"), "{err}");

    let future = write_project("err_future", r#"{"version":5}"#);
    let err = failure(&["--project", future.s()]);
    assert!(err.contains("unsupported project version 5"), "{err}");

    let missing = tmp("missing.json");
    let err = failure(&["--project", missing.s()]);
    assert!(err.contains(missing.s()), "{err}");

    let long = write_project("err_long", &TEE.replace("120", "1441"));
    let err = failure(&["--project", long.s()]);
    assert!(
        err.contains("duration_min") && err.contains("1440"),
        "{err}"
    );

    let rect = write_project(
        "err_cell",
        r#"{"version":1,"section":{"rect":{"b":100,"h":200}},"fire":"iso834","duration_min":10}"#,
    );
    let err = failure(&["--project", rect.s(), "--cell", "150"]);
    assert!(err.contains("--cell"), "{err}");
}

#[test]
fn project_rect_points_equal_flags() {
    let json = r#"{"version":1,"section":{"rect":{"b":300,"h":600}},
        "exposure":["fire","fire","ambient","fire"],"fire":"iso834","duration_min":10}"#;
    let path = write_project("pts", json);
    let pts = ["--points", "150,300;0,0", "--cell", "20"];
    let p = csv("pts_p", &[&["--project", path.s()], &pts[..]].concat());
    let f = csv(
        "pts_f",
        &[
            &[
                "--b",
                "300",
                "--h",
                "600",
                "--fire",
                "bottom,left,right",
                "--minutes",
                "10",
            ][..],
            &pts[..],
        ]
        .concat(),
    );
    assert_eq!(data_lines(&p), data_lines(&f));
}

#[test]
fn project_tee_points() {
    let tee = write_project("tee_pts", &TEE.replace("120", "10"));
    let out = csv(
        "tee_pts_out",
        &[
            "--project",
            tee.s(),
            "--cell",
            "20",
            "--points",
            "240,100;160,320;400,400",
        ],
    );
    let rows = data_lines(&out);
    // header row + (t = 0, 5, 10 min) x 3 points
    assert_eq!(rows.len(), 1 + 3 * 3, "{out}");
    assert!(rows[1].starts_with("0,240.000,100.000,"), "{}", rows[1]);
    // re-entrant corner (on the boundary) is in; just left of the web face is the void
    let err = failure(&["--project", tee.s(), "--cell", "20", "--points", "159,200"]);
    assert!(err.contains("outside the section"), "{err}");
}

const REINFORCED: &str = include_str!("../../../docs/examples/reinforced.json");

#[test]
fn v3_hybrid_uses_the_selected_fire_in_csv_and_solver() {
    let run = |name, json| {
        let path = write_project(name, json);
        csv(
            name,
            &["--project", path.s(), "--cell", "40", "--every", "60"],
        )
    };
    let astm = run("hybrid_astm", HYBRID);
    assert!(astm.contains("# fire: ASTM E119;"));
    assert_tail_equals(&astm, &core_final_rows(HYBRID, 0.04, 60));
    let iso = run("hybrid_iso", &HYBRID.replace("astm_e119", "iso834"));
    assert!(iso.contains("# fire: ISO 834;"));
    assert_ne!(data_lines(&astm), data_lines(&iso));
}

#[test]
fn gfrp_stirrups_alone_cannot_select_a_longitudinal_method() {
    let mut file = serde_json::json!(Project::from_json(REINFORCED).unwrap());
    file["reinforcement"]["stirrups"]["material"] =
        serde_json::json!({"type":"gfrp","f_fu_mpa":900,"e_f_mpa":48000});
    let project = write_project("links_only", &file.to_string());
    let thermal = write_project("keep_thermal", "existing thermal");
    let output = write_project("keep_mechanical", "existing mechanical");
    for flag in ["--check", "--trace", "--results"] {
        let err = failure(&[
            "--project",
            project.s(),
            "--out",
            thermal.s(),
            flag,
            output.s(),
        ]);
        assert!(err.contains("require longitudinal GFRP"), "{err}");
        assert_eq!(
            std::fs::read_to_string(&thermal.0).unwrap(),
            "existing thermal"
        );
        assert_eq!(
            std::fs::read_to_string(&output.0).unwrap(),
            "existing mechanical"
        );
    }
}

#[test]
fn upgrading_v2_steel_keeps_mechanical_csv_and_trace_identical() {
    let run = |name, json| {
        let input = write_project(name, json);
        let csv = tmp("steel.csv");
        let trace = tmp("steel.trace");
        let result = calcina(&[
            "--project",
            input.s(),
            "--cell",
            "40",
            "--check",
            csv.s(),
            "--trace",
            trace.s(),
        ]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        (
            std::fs::read(&csv.0).unwrap(),
            std::fs::read(&trace.0).unwrap(),
        )
    };
    let v4 = Project::from_json(REINFORCED).unwrap().to_json();
    assert_eq!(run("steel_v2", REINFORCED), run("steel_v4", &v4));
}

fn minute_frames(project: &Project, mesh: &calcina_core::mesh::Mesh) -> Vec<Vec<f64>> {
    let section = project.section().unwrap();
    let per_minute = (60.0 / DT) as usize;
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(project.fire.gas()),
        DT,
        project.duration_min as usize * per_minute,
        |step, t| {
            if step.is_multiple_of(per_minute) {
                frames.push(t.to_vec());
            }
        },
    )
    .unwrap();
    frames
}

#[test]
fn parametric_trace_without_reinforcement_preserves_inputs() {
    let json = include_str!("../../../docs/examples/parametric-sx042a.json");
    let input = write_project("gas_only", json);
    let trace = tmp("gas_only_trace");
    failure(&["--project", input.s(), "--thermal-trace", input.s()]);
    assert_eq!(std::fs::read_to_string(&input.0).unwrap(), json);
    csv(
        "gas_only",
        &[
            "--project",
            input.s(),
            "--thermal-trace",
            trace.s(),
            "--cell",
            "30",
            "--every",
            "30",
        ],
    );
    let gas = read_json(&trace);
    assert_eq!(gas["gas_c"].as_array().unwrap().len(), 181);
    assert_eq!(gas["exposed_h_w_m2_k"], 35.0);
    let annex = &gas["annex_a"];
    assert_eq!(annex["regime"], "ventilation_controlled");
    assert!(annex["gamma_lim"].is_null());
    assert!((annex["peak_min"].as_f64().unwrap() - 21.3047).abs() < 6e-5);
    assert!((annex["peak_c"].as_f64().unwrap() - 1052.2573).abs() < 6e-5);
}

#[test]
fn parametric_csv_results_and_cooling_trace_match_core() {
    use calcina_core::mechanics::{ThermalHistory, check::Mechanics};
    let json = include_str!("../../../docs/examples/parametric-beam.json");
    let input = write_project("cooling", json);
    let mech = tmp("cooling_check");
    let results = tmp("cooling_results");
    let trace = tmp("cooling_trace");
    csv(
        "cooling_csv",
        &[
            "--project",
            input.s(),
            "--check",
            mech.s(),
            "--results",
            results.s(),
            "--trace",
            trace.s(),
            "--trace-minute",
            "75",
            "--every",
            "7",
        ],
    );
    let project = Project::from_json(json).unwrap();
    let mesh = project.section().unwrap().mesh(0.01);
    let frames = minute_frames(&project, &mesh);
    let method = Mechanics::new(&project, &mesh).unwrap();
    let expected = method.check(&frames).unwrap();
    let result = read_json(&results);
    assert_eq!(result, serde_json::json!(expected));
    assert_eq!(
        result["isotherm500"]["demand"]["failure"]["status"],
        "failed_cooling"
    );
    assert_eq!(result["zones_error"], "zones_standard_fire_only");
    assert_eq!(result.get("zones"), Some(&serde_json::Value::Null));
    let mut history = ThermalHistory::new(project.fire);
    let output = std::fs::read_to_string(&mech.0).unwrap();
    let mut lines = output.lines().skip(1);
    for (m, frame) in frames.iter().enumerate() {
        let field = history.advance(frame);
        if m == 75 {
            assert_eq!(
                read_json(&trace),
                serde_json::json!(method.trace(m, field).unwrap())
            );
        }
        let row: Vec<_> = lines.next().unwrap().split(',').collect();
        assert_eq!(row.len(), 8);
        assert_eq!(&row[3..5], &["", ""]);
        let sagging = expected.isotherm500.points[m].sagging.moment().unwrap() / 1000.;
        assert!((row[1].parse::<f64>().unwrap() - sagging).abs() < 1e-10);
        let shear = expected.shear.points[m].resistance_n.unwrap() / 1000.;
        assert!((row[5].parse::<f64>().unwrap() - shear).abs() < 1e-10);
    }
    assert!(lines.next().is_none());
}

#[test]
fn separate_minute_csv_and_selected_trace_match_core() {
    use calcina_core::mechanics::check::Mechanics;
    let input = write_project("mechanics", REINFORCED);
    let mechanical = tmp("mechanics.csv");
    let trace = tmp("trace.json");
    let results = tmp("steel_results.json");
    let options = [
        "--project",
        input.s(),
        "--every",
        "7",
        "--points",
        "150,250",
        "--cell",
        "20",
    ];
    let mut args = options.to_vec();
    args.extend([
        "--results",
        results.s(),
        "--check",
        mechanical.s(),
        "--trace",
        trace.s(),
        "--trace-minute",
        "13",
    ]);
    let thermal = csv("thermal_with_checks", &args);
    assert_eq!(thermal, csv("thermal_only", &options));

    let project = Project::from_json(REINFORCED).unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.02);
    let frames = minute_frames(&project, &mesh);
    let method = Mechanics::new(&project, &mesh).unwrap();
    let expected = method.check(&frames).unwrap();
    assert_eq!(read_json(&results), serde_json::json!(expected));
    let output = std::fs::read_to_string(&mechanical.0).unwrap();
    let mut lines = output.lines();
    assert_eq!(
        lines.next().unwrap(),
        "time_min,m_rd_fi_500_sagging_knm,m_rd_fi_500_hogging_knm,m_rd_fi_zones_sagging_knm,m_rd_fi_zones_hogging_knm,v_rd_fi_kn,m_ed_fi_knm,v_ed_fi_kn"
    );
    for minute in 0..frames.len() {
        let mut row = lines.next().unwrap().split(',');
        assert_eq!(row.next().unwrap().parse::<usize>().unwrap(), minute);
        let iso = &expected.isotherm500.points[minute];
        let zones = &expected.zones.as_ref().unwrap().points[minute];
        for value in [
            iso.sagging.moment(),
            iso.hogging.moment(),
            zones.sagging.moment(),
            zones.hogging.moment(),
            expected.shear.points[minute].resistance_n,
            Some(60000.0),
            Some(35000.0),
        ] {
            let cell = row.next().unwrap();
            match value {
                Some(v) => assert!((cell.parse::<f64>().unwrap() - v / 1000.0).abs() < 1e-10),
                None => assert!(cell.is_empty()),
            }
        }
        assert!(row.next().is_none());
    }
    assert!(lines.next().is_none());
    let read_trace =
        || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&trace.0).unwrap()).unwrap();
    assert_eq!(
        read_trace(),
        serde_json::json!(method.trace(13, &frames[13]).unwrap())
    );
    for minute in [60, 0] {
        let mut args = options.to_vec();
        args.extend(["--trace", trace.s()]);
        if minute == 0 {
            args.extend(["--trace-minute", "0"]);
        }
        assert!(calcina(&args).status.success());
        assert_eq!(
            read_trace(),
            serde_json::json!(method.trace(minute, &frames[minute]).unwrap())
        );
    }
}

#[test]
fn mechanical_output_errors_preserve_inputs_and_existing_files() {
    let path = write_project("guard", REINFORCED);
    let output = write_project("existing", "keep");
    for args in [
        vec!["--results", path.s()],
        vec!["--end-fields", path.s(), "--results", output.s()],
        vec!["--results", output.s(), "--check", output.s()],
        vec!["--compare", output.s(), "--comparison", output.s()],
        vec!["--compare", output.s()],
        vec!["--comparison", output.s()],
        vec!["--end-fields", output.s()],
        vec!["--check", path.s()],
        vec!["--trace", path.s()],
        vec!["--out", output.s(), "--check", output.s()],
        vec!["--trace", output.s(), "--check", output.s()],
        vec!["--trace", output.s(), "--trace-minute", "61"],
        vec!["--trace-minute", "0"],
    ] {
        let mut full = vec!["--project", path.s()];
        full.extend(args);
        failure(&full);
        assert_eq!(std::fs::read_to_string(&path.0).unwrap(), REINFORCED);
        assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep");
    }
}

fn read_json(path: &Tmp) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(&path.0).unwrap()).unwrap()
}

#[test]
fn hybrid_outputs_match_standalone_checks_on_one_full_history() {
    use calcina_core::mechanics::{
        Bending,
        aci_flexure::AciFlexure,
        anchorage::{Anchorage, EndFields},
        comparison::Comparison,
        shear::Shear,
    };
    use serde_json::json;
    let mut file = serde_json::from_str::<serde_json::Value>(HYBRID).unwrap();
    file["actions"] = json!({"m_ed_fi_knm":150,"v_ed_fi_kn":75});
    let input = write_project("hybrid_mechanics", &file.to_string());
    let project = Project::from_json(&file.to_string()).unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.02);
    let per_minute = (60.0 / DT) as usize;
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(project.fire.gas()),
        DT,
        project.duration_min as usize * per_minute,
        |step, t| {
            if step.is_multiple_of(per_minute) {
                frames.push(t.to_vec());
            }
        },
    )
    .unwrap();
    let hot = vec![115.0; mesh.nodes.len()];
    let mut ends = vec![EndFields::default(); frames.len()];
    ends[13].end = Some(&hot);
    let temperatures: Vec<_> = ends.iter().map(|f| f.end).collect();
    let end_file = write_project("hot_end", &json!({"end":temperatures}).to_string());
    let request = write_project("models", r#"{"kind":"models"}"#);
    let results = tmp("hybrid_results.json");
    let trace = tmp("hybrid_trace.json");
    let pair = tmp("hybrid_models.json");
    let checks = tmp("hybrid_checks.csv");
    let thermal = csv(
        "hybrid_thermal",
        &[
            "--project",
            input.s(),
            "--points",
            "150,250",
            "--every",
            "7",
            "--cell",
            "20",
            "--check",
            checks.s(),
            "--results",
            results.s(),
            "--end-fields",
            end_file.s(),
            "--trace",
            trace.s(),
            "--trace-minute",
            "13",
            "--compare",
            request.s(),
            "--comparison",
            pair.s(),
        ],
    );
    assert_eq!(data_lines(&thermal).len(), 10); // Header, 0, 7, ..., 56.
    let flexure = AciFlexure::new(&project, &mesh).unwrap();
    let shear = Shear::aci(&project, &mesh).unwrap();
    let moments = flexure.series(&frames).unwrap();
    let forces = shear.series(&frames).unwrap();
    let curves = read_json(&results);
    assert_eq!(curves["flexure"], json!(moments));
    assert_eq!(curves["shear"], json!(forces));
    assert_eq!(
        curves["anchorage"],
        json!(
            Anchorage::new(&project, &mesh)
                .unwrap()
                .series(&ends)
                .unwrap()
        )
    );
    let models = Comparison::new(&project, &mesh, &frames)
        .unwrap()
        .models()
        .unwrap();
    assert_eq!(read_json(&pair), json!(models));
    let steps = read_json(&trace);
    for (i, direction) in [Bending::Sagging, Bending::Hogging].into_iter().enumerate() {
        assert_eq!(
            steps["aci"][i],
            json!(flexure.trace(13, &frames[13], direction).unwrap())
        );
    }
    assert_eq!(steps["shear"], json!(shear.trace(13, &frames[13]).unwrap()));
    let csv = std::fs::read_to_string(&checks.0).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
        lines.next().unwrap(),
        "time_min,m_n_fi_sagging_knm,m_n_fi_hogging_knm,v_n_fi_kn,m_ed_fi_knm,v_ed_fi_kn"
    );
    for (minute, m) in moments.points.iter().enumerate() {
        let mut row = lines.next().unwrap().split(',');
        assert_eq!(row.next().unwrap().parse::<usize>().unwrap(), minute);
        for expected in [
            m.sagging.moment(),
            m.hogging.moment(),
            forces.points[minute].resistance_n,
            Some(150000.0),
            Some(75000.0),
        ] {
            let cell = row.next().unwrap();
            match expected {
                Some(v) => assert!((cell.parse::<f64>().unwrap() - v / 1000.0).abs() < 1e-10),
                None => assert!(cell.is_empty()),
            }
        }
        assert!(row.next().is_none());
    }
    assert!(lines.next().is_none());
}

#[test]
fn bad_comparisons_and_end_fields_leave_existing_files_intact() {
    use serde_json::json;
    let input = write_project("hybrid_guard", HYBRID);
    let thermal = write_project("safe_thermal", "thermal");
    let output = write_project("safe_results", "results");
    let mut b = serde_json::from_str::<serde_json::Value>(HYBRID).unwrap();
    // Keep the geometry and duration identical so only the curve can
    // invalidate reuse of A's thermal history.
    let mut parametric = b.clone();
    parametric["version"] = 4.into();
    parametric["fire"] = json!({"parametric": {
        "o": 0.1024, "b": 1234, "q_td": 181.8, "growth": "medium"
    }});
    b["duration_min"] = 15.into();
    for (data, flag, dest, expected) in [
        (
            json!({"kind":"variants","project":parametric}),
            "--compare",
            "--comparison",
            "thermal inputs differ",
        ),
        (
            json!({"kind":"variants","project":b}),
            "--compare",
            "--comparison",
            "thermal inputs differ",
        ),
        (
            json!({"kind":"models","row":0}),
            "--compare",
            "--comparison",
            "unknown field",
        ),
        (
            json!({"start":[null]}),
            "--end-fields",
            "--results",
            "including zero",
        ),
        (
            json!({"end":vec![vec![20];61]}),
            "--end-fields",
            "--results",
            "end anchorage temperature field at minute 0",
        ),
    ] {
        let request = write_project("bad_request", &data.to_string());
        let err = failure(&[
            "--project",
            input.s(),
            "--out",
            thermal.s(),
            flag,
            request.s(),
            dest,
            output.s(),
        ]);
        assert!(err.contains(expected), "{err}");
        assert_eq!(std::fs::read_to_string(&thermal.0).unwrap(), "thermal");
        assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "results");
    }
}
