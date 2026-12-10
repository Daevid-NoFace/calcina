//! Mesh convergence of the 2D solver on a T section (flange 480x160 mm, web 160 mm, h 480 mm).
//!
//! Constant material (k 1.5, rho 2300, cp 1000), ISO 834 on every edge except the top (ambient),
//! 30 min. Three nested meshes c, c/2, c/4 with dt = 60 s * (c / 0.04)^2 (dt proportional to
//! cell^2, backward Euler: O(dt) + O(dx^2), so the error ratio should be about 4).
//! Every thickness is a multiple of 160 mm, so interval counts double exactly and the
//! coarse nodes exist in the finer meshes.
//!
//! Corner zone: nodes within 2c (Euclidean) of a re-entrant corner (0.16, 0.32) or (0.32, 0.32).
//! They are excluded from the asserted ratio: a re-entrant corner is singular (flux ~ r^-1/3).

use calcina_core::material::Material;
use calcina_core::section::{Edge, Exposure, Section, T_INITIAL};
use calcina_core::thermal2d::solve;

const MATERIAL: Material = Material {
    k: 1.5,
    rho: 2300.0,
    cp: 1000.0,
};
const CORNERS: [[f64; 2]; 2] = [[0.16, 0.32], [0.32, 0.32]];

/// Nodes and final field at 30 min for cell size `cell` [m].
fn run(cell: f64, dt: f64) -> (Vec<[f64; 2]>, Vec<f64>) {
    let mut edges: Vec<Edge> = Section::tee(0.48, 0.16, 0.16, 0.48)
        .unwrap()
        .edges()
        .to_vec();
    for e in &mut edges {
        e.exposure = if (e.start[1] - 0.48).abs() < 1e-12 {
            Exposure::Ambient
        } else {
            Exposure::Fire
        };
    }
    let section = Section::new(edges).unwrap();
    let mesh = section.mesh(cell);
    let steps = (30.0 * 60.0 / dt).round() as usize;
    let t = solve(
        &mesh,
        &MATERIAL,
        T_INITIAL,
        &section.boundaries(),
        dt,
        steps,
        |_, _| {},
    )
    .expect("Picard converges")
    .t;
    (mesh.nodes, t)
}

/// Index of the node of `nodes` at `p` (tolerance 1e-9 m), if any.
fn find(nodes: &[[f64; 2]], p: [f64; 2]) -> Option<usize> {
    nodes
        .iter()
        .position(|q| (q[0] - p[0]).abs() < 1e-9 && (q[1] - p[1]).abs() < 1e-9)
}

/// Max |T_a - T_b| over the nodes of `base`, as (away from corners, corner zone), each with
/// the node where the maximum occurs. `a` and `b` are looked up by coordinate.
type Field = (Vec<[f64; 2]>, Vec<f64>);
type Max = (f64, [f64; 2]);

fn diff(base: &[[f64; 2]], a: &Field, b: &Field, cell: f64) -> (Max, Max) {
    let (mut far, mut near) = ((0.0, [0.0; 2]), (0.0, [0.0; 2]));
    for &p in base {
        let ta = a.1[find(&a.0, p).expect("node exists in mesh a")];
        let tb = b.1[find(&b.0, p).expect("node exists in mesh b")];
        let in_corner = CORNERS
            .iter()
            .any(|c| (p[0] - c[0]).hypot(p[1] - c[1]) <= 2.0 * cell);
        let slot = if in_corner { &mut near } else { &mut far };
        if (ta - tb).abs() > slot.0 {
            *slot = ((ta - tb).abs(), p);
        }
    }
    (far, near)
}

/// Runs c, c/2, c/4; returns (e1, e2) away from corners and in the corner zone, with the
/// node of each e2.
fn ratios(c: f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) {
    let dt = 60.0 * (c / 0.04) * (c / 0.04);
    let (m0, m1, m2) = (run(c, dt), run(c / 2.0, dt / 4.0), run(c / 4.0, dt / 16.0));
    assert!(m1.0.len() > m0.0.len() && m2.0.len() > m1.0.len());
    let (far1, near1) = diff(&m0.0, &m0, &m1, c);
    let (far2, near2) = diff(&m0.0, &m1, &m2, c);
    ([far1.0, far2.0], [near1.0, near2.0], far2.1, near2.1)
}

fn report(label: &str, e: [f64; 2], at: [f64; 2]) {
    eprintln!(
        "{label}: e1 = {:.5}, e2 = {:.5}, r = {:.3}, e2 max at {at:?}",
        e[0],
        e[1],
        e[0] / e[1]
    );
}

#[test]
fn tee_converges_with_ratio_about_4() {
    // Measured (c = 0.04, 40/20/10 mm, dt 60/15/3.75 s, 30 min): away from corners
    // e1 = 17.828, e2 = 4.747 °C, r = 3.756, e2 maximum at the node (0.24, 0.08);
    // corner zone: e1 = 15.801, e2 = 10.580, r = 1.494 (printed, not asserted).
    // e2 bound = 6.0 °C (about 1.25x measured).
    let (far, near, at_far, at_near) = ratios(0.04);
    report("c = 0.04 away from corners", far, at_far);
    report("c = 0.04 corner zone      ", near, at_near);
    let r = far[0] / far[1];
    assert!(r > 3.5 && r < 4.5, "ratio {r}");
    assert!(far[1] < 6.0, "e2 {}", far[1]);
}

#[test]
#[ignore = "slow: run with --release -- --ignored --nocapture"]
fn tee_converges_fine() {
    let (far, near, at_far, at_near) = ratios(0.02);
    report("c = 0.02 away from corners", far, at_far);
    report("c = 0.02 corner zone      ", near, at_near);
}
