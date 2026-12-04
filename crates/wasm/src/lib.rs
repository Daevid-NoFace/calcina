//! WASM boundary for the web UI.
//!
//! [`run`] holds all the logic in plain Rust (testable natively); [`simulate`]
//! is a thin `wasm-bindgen` wrapper that turns errors into JS exceptions.
//! Lengths are in metres [m] unless a name says `_mm`, temperatures in °C.

use pyrosec_core::contour::isotherm;
use pyrosec_core::fire::Gas;
use pyrosec_core::mesh::{Face, Mesh};
use pyrosec_core::standards::ec2_2004::Ec2Concrete;
use pyrosec_core::thermal2d::{Boundary, solve};
use wasm_bindgen::prelude::*;

/// Target mesh cell size [mm]; the actual size is `b / round(b / CELL_MM)`, so ≈10 mm.
const CELL_MM: f64 = 10.0;
/// Time step [s].
const DT: f64 = 30.0;
/// Concrete: EN 1992-1-2:2004 properties, moisture 1.5 % by weight, 2300 kg/m³ at 20 °C.
const CONCRETE: Ec2Concrete = Ec2Concrete {
    moisture: 1.5,
    rho_20: 2300.0,
};
/// Initial temperature [°C].
const T_INITIAL: f64 = 20.0;
/// Convection coefficient on exposed faces (ISO 834) [W/(m²·K)]; radiation is added separately.
const H_EXPOSED: f64 = 25.0;
/// Convection coefficient on unexposed faces [W/(m²·K)]: 4 plus radiation (EN 1991-1-2 §3.1);
/// the 9 W/(m²·K) alternative lumps radiation in and is not used.
const H_UNEXPOSED: f64 = 4.0;
/// Surface emissivity of concrete [-] (EN 1991-1-2 §3.1), on all faces.
const EMISSIVITY: f64 = 0.7;
/// Ambient gas temperature on unexposed faces [°C].
const T_AMBIENT: f64 = 20.0;
/// Isotherm level reported to the UI [°C].
const ISO_LEVEL: f64 = 500.0;

/// Result of a simulation. Field data is nodal temperatures [°C] as f32, minute-major.
#[wasm_bindgen]
pub struct Simulation {
    nx: usize,
    ny: usize,
    minutes: usize,
    frames: Vec<f32>,
    iso: Vec<f32>,
    iso_offsets: Vec<u32>,
    d500: Vec<f32>,
}

#[wasm_bindgen]
impl Simulation {
    /// Number of cells along x.
    #[wasm_bindgen(getter)]
    pub fn nx(&self) -> usize {
        self.nx
    }

    /// Number of cells along y.
    #[wasm_bindgen(getter)]
    pub fn ny(&self) -> usize {
        self.ny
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

    /// 500 °C isotherm segments [m], flattened `[x1, y1, x2, y2, ...]` for all frames.
    ///
    /// Each call copies the whole buffer into a new JS typed array: call it once
    /// from JS and keep the result.
    #[wasm_bindgen(getter)]
    pub fn iso(&self) -> Vec<f32> {
        self.iso.clone()
    }

    /// `minutes + 2` start indices into `iso` (f32 units); the last equals `iso.len()`.
    ///
    /// Each call copies the whole buffer into a new JS typed array: call it once
    /// from JS and keep the result.
    #[wasm_bindgen(getter)]
    pub fn iso_offsets(&self) -> Vec<u32> {
        self.iso_offsets.clone()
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

/// Runs the simulation (plain Rust; [`simulate`] wraps it for JS).
///
/// Section `b_mm` x `h_mm` [mm] (each in 100..=2000), cells of ≈10 mm
/// (`nx = round(b_mm / 10)`, so the cell size is `b_mm / nx`), EN 1992-1-2
/// concrete (u = 1.5 %, 2300 kg/m³ at 20 °C, lower-limit conductivity), initial 20 °C.
/// Exposed faces: ISO 834 with h = 25 W/(m²·K) and ε = 0.7; others: 20 °C with
/// h = 4 W/(m²·K) and ε = 0.7 (convection plus radiation, Picard iteration).
/// Time step 30 s, `duration_min` in 15..=240; one frame per minute plus the
/// initial one.
///
/// `d500[m]` [mm] is the depth of the 500 °C isotherm on the axis x = b/2,
/// measured from the bottom face (minimum y over the crossings of the axis).
/// It is NaN when the bottom face is unexposed or the isotherm does not cross the axis.
pub fn run(
    b_mm: f64,
    h_mm: f64,
    bottom: bool,
    top: bool,
    left: bool,
    right: bool,
    duration_min: u32,
) -> Result<Simulation, String> {
    let dim_ok = |v: f64| v.is_finite() && (100.0..=2000.0).contains(&v);
    if !dim_ok(b_mm) || !dim_ok(h_mm) {
        return Err(format!(
            "section width and height must be between 100 and 2000 mm, got {b_mm} x {h_mm}"
        ));
    }
    if !(15..=240).contains(&duration_min) {
        return Err(format!(
            "duration must be between 15 and 240 min, got {duration_min}"
        ));
    }
    if !(bottom || top || left || right) {
        return Err("at least one face must be exposed to fire".to_string());
    }

    let nx = (b_mm / CELL_MM).round() as usize;
    let ny = (h_mm / CELL_MM).round() as usize;
    let (w, h) = (b_mm / 1000.0, h_mm / 1000.0);
    let mesh = Mesh::rectangle(w, h, nx, ny);
    let bcs: Vec<(Face, Boundary)> = [
        (Face::Bottom, bottom),
        (Face::Top, top),
        (Face::Left, left),
        (Face::Right, right),
    ]
    .into_iter()
    .map(|(face, exposed)| {
        let bc = if exposed {
            Boundary::Convection {
                h: H_EXPOSED,
                emissivity: EMISSIVITY,
                gas: Gas::Iso834,
            }
        } else {
            Boundary::Convection {
                h: H_UNEXPOSED,
                emissivity: EMISSIVITY,
                gas: Gas::Constant(T_AMBIENT),
            }
        };
        (face, bc)
    })
    .collect();

    let minutes = duration_min as usize;
    let n_nodes = mesh.nodes.len();
    let mut frames: Vec<f32> = Vec::with_capacity((minutes + 1) * n_nodes);
    let mut iso: Vec<f32> = Vec::new();
    let mut iso_offsets: Vec<u32> = Vec::with_capacity(minutes + 2);
    let mut d500: Vec<f32> = Vec::with_capacity(minutes + 1);

    let mut record = |field: &[f64]| {
        frames.extend(field.iter().map(|&t| t as f32));
        iso_offsets.push(iso.len() as u32);
        let segs = isotherm(&mesh, field, ISO_LEVEL);
        for [[x1, y1], [x2, y2]] in &segs {
            iso.extend([*x1 as f32, *y1 as f32, *x2 as f32, *y2 as f32]);
        }
        let d = if bottom {
            min_y_on_axis(&segs, w / 2.0).map_or(f32::NAN, |y| (y * 1000.0) as f32)
        } else {
            f32::NAN
        };
        d500.push(d);
    };

    record(&vec![T_INITIAL; n_nodes]);
    solve(
        &mesh,
        &CONCRETE,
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
    iso_offsets.push(iso.len() as u32);

    Ok(Simulation {
        nx,
        ny,
        minutes,
        frames,
        iso,
        iso_offsets,
        d500,
    })
}

/// JS entry point: see [`run`] for the model and the validation ranges.
#[wasm_bindgen]
pub fn simulate(
    b_mm: f64,
    h_mm: f64,
    bottom: bool,
    top: bool,
    left: bool,
    right: bool,
    duration_min: u32,
) -> Result<Simulation, JsError> {
    run(b_mm, h_mm, bottom, top, left, right, duration_min).map_err(|e| JsError::new(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam(duration: u32) -> Simulation {
        run(300.0, 500.0, true, false, true, true, duration).unwrap()
    }

    fn n_nodes(s: &Simulation) -> usize {
        (s.nx + 1) * (s.ny + 1)
    }

    #[test]
    fn frame_count_and_initial_frame() {
        let s = beam(120);
        let n = n_nodes(&s);
        assert_eq!(s.minutes, 120);
        assert_eq!(s.frames.len(), 121 * n);
        assert!(s.frames[..n].iter().all(|&t| t == 20.0));
        assert_eq!(s.iso_offsets.len(), 122);
        assert!(s.iso_offsets.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(*s.iso_offsets.last().unwrap() as usize, s.iso.len());
    }

    #[test]
    fn frame_matches_independent_solve() {
        let s = beam(120);
        let n = n_nodes(&s);
        let mesh = Mesh::rectangle(0.3, 0.5, 30, 50);
        let exposed = Boundary::Convection {
            h: 25.0,
            emissivity: 0.7,
            gas: Gas::Iso834,
        };
        let cold = Boundary::Convection {
            h: 4.0,
            emissivity: 0.7,
            gas: Gas::Constant(20.0),
        };
        let bcs = [
            (Face::Bottom, exposed),
            (Face::Top, cold),
            (Face::Left, exposed),
            (Face::Right, exposed),
        ];
        let m = 30;
        let reference = solve(&mesh, &CONCRETE, 20.0, &bcs, 30.0, 2 * m, |_, _| {})
            .unwrap()
            .t;
        for (a, b) in s.frames[m * n..(m + 1) * n].iter().zip(&reference) {
            assert!((*a as f64 - b).abs() < 1e-3, "{a} vs {b}");
        }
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
        let s = run(300.0, 500.0, false, true, true, true, 60).unwrap();
        assert!(s.d500.iter().all(|d| d.is_nan()));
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
    fn out_of_range_inputs_err() {
        assert!(run(50.0, 500.0, true, false, false, false, 60).is_err());
        assert!(run(300.0, 5000.0, true, false, false, false, 60).is_err());
        assert!(run(300.0, 500.0, true, false, false, false, 10).is_err());
        assert!(run(300.0, 500.0, true, false, false, false, 300).is_err());
        assert!(run(300.0, 500.0, false, false, false, false, 60).is_err());
        assert!(run(f64::NAN, 500.0, true, false, false, false, 60).is_err());
    }

    fn time_it(label: &str, b: f64, h: f64, faces: [bool; 4], dur: u32) {
        let t = std::time::Instant::now();
        let s = run(b, h, faces[0], faces[1], faces[2], faces[3], dur).unwrap();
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
        time_it(
            "default beam 300x500 120 min",
            300.0,
            500.0,
            [true, false, true, true],
            120,
        );
    }
}
