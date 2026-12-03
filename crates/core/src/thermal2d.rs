//! 2D transient conduction on T3 (linear triangle) meshes.
//!
//! Plane problem: all quantities are per metre of depth out of plane.
//! SI units, temperatures in °C.
//!
//! Time stepping is backward Euler: (C/dt + K + H)·T_new = C/dt·T_old + f,
//! where H and f come from convective faces (Robin, q = h·(T_gas − T)), lumped
//! per edge: h·L/2 on the diagonal of each edge node, h·L/2·T_gas(t_new) on
//! the right-hand side. Fixed temperatures (Dirichlet) are imposed by
//! symmetric elimination and win over convection at shared nodes. The matrix
//! is constant, symmetric positive definite and factorized once (sparse
//! Cholesky from `faer`); only the right-hand side changes per step.

use crate::fire::Gas;
use crate::material::Material;
use crate::mesh::{Face, Mesh};
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{MatMut, Side};

/// Conductivity matrix of one T3 element [W/K per m of depth].
///
/// With signed area A, b_i = y_j − y_k and c_i = x_k − x_j for (i, j, k)
/// cyclic, the matrix is K_ij = k/(4A) · (b_i·b_j + c_i·c_j).
/// Nodes must be counter-clockwise.
///
/// `xy`: node coordinates [m], counter-clockwise; `k`: thermal conductivity [W/(m·K)].
pub fn element_conductivity(xy: [[f64; 2]; 3], k: f64) -> [[f64; 3]; 3] {
    let [[x0, y0], [x1, y1], [x2, y2]] = xy;
    let area = 0.5 * ((x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0));
    assert!(
        area > 0.0,
        "triangle must be counter-clockwise with positive area, got {area}"
    );
    let b = [y1 - y2, y2 - y0, y0 - y1];
    let c = [x2 - x1, x0 - x2, x1 - x0];
    let mut ke = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            ke[i][j] = k / (4.0 * area) * (b[i] * b[j] + c[i] * c[j]);
        }
    }
    ke
}

/// Global conductivity matrix as unsummed triplets (row, col, value) [W/K per m of depth].
///
/// Each triangle contributes its 3×3 element matrix at its node indices, so
/// there are 9 triplets per triangle. Duplicate (row, col) pairs are meant to
/// be summed by the sparse solver.
pub fn assemble_conductivity(mesh: &Mesh, material: &Material) -> Vec<(usize, usize, f64)> {
    let mut triplets = Vec::with_capacity(9 * mesh.triangles.len());
    for tri in &mesh.triangles {
        let xy = [mesh.nodes[tri[0]], mesh.nodes[tri[1]], mesh.nodes[tri[2]]];
        let ke = element_conductivity(xy, material.k);
        for i in 0..3 {
            for j in 0..3 {
                triplets.push((tri[i], tri[j], ke[i][j]));
            }
        }
    }
    triplets
}

/// Lumped heat capacity per node, ρ·cp·A/3 from each adjacent triangle [J/K per m of depth].
///
/// Each triangle gives a third of its heat capacity ρ·cp·A to each of its nodes.
pub fn lumped_capacity(mesh: &Mesh, material: &Material) -> Vec<f64> {
    let mut c = vec![0.0; mesh.nodes.len()];
    for (e, tri) in mesh.triangles.iter().enumerate() {
        let area = mesh.signed_area(e);
        assert!(
            area > 0.0,
            "triangle must be counter-clockwise with positive area, got {area}"
        );
        for &n in tri {
            c[n] += material.rho * material.cp * area / 3.0;
        }
    }
    c
}

/// Boundary condition on one face of the rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Boundary {
    /// Fixed temperature [°C] (Dirichlet)
    Fixed(f64),
    /// Convection q = h·(T_gas − T) (Robin)
    Convection {
        /// Heat transfer coefficient [W/(m²·K)]
        h: f64,
        /// Gas temperature curve [°C]
        gas: Gas,
    },
}

/// Backward-Euler transient conduction; returns nodal temperatures [°C] after `steps` steps of size `dt` [s].
///
/// `t_initial`: initial uniform temperature [°C].
/// `bcs`: boundary condition per face; faces not listed are insulated, and a
/// face may be listed only once. At a node shared by a fixed and a convective
/// face, the fixed temperature wins.
///
/// `on_step` is called once after each completed step with `n` = number of
/// completed steps (`1..=steps`) and the field at time `n·dt` [°C]. It is never
/// called with the initial field (frame 0 is the caller's job) and is called
/// exactly `steps` times.
pub fn solve(
    mesh: &Mesh,
    material: &Material,
    t_initial: f64,
    bcs: &[(Face, Boundary)],
    dt: f64,
    steps: usize,
    mut on_step: impl FnMut(usize, &[f64]),
) -> Vec<f64> {
    assert!(
        dt.is_finite() && dt > 0.0,
        "dt must be finite and positive, got {dt}"
    );
    assert!(material.k > 0.0, "k must be positive, got {}", material.k);
    assert!(
        material.rho * material.cp > 0.0,
        "rho*cp must be positive, got {}",
        material.rho * material.cp
    );
    assert!(t_initial.is_finite(), "t_initial must be finite");
    for (i, (face, bc)) in bcs.iter().enumerate() {
        assert!(
            bcs[..i].iter().all(|(f, _)| f != face),
            "face listed twice: {face:?}"
        );
        match *bc {
            Boundary::Fixed(t) => assert!(t.is_finite(), "fixed temperatures must be finite"),
            Boundary::Convection { h, gas } => {
                assert!(
                    h.is_finite() && h > 0.0,
                    "h must be finite and positive, got {h}"
                );
                if let Gas::Constant(t) = gas {
                    assert!(t.is_finite(), "gas temperature must be finite");
                }
            }
        }
    }

    let n = mesh.nodes.len();

    // Fixed temperature per node (None = free).
    let mut fixed_t: Vec<Option<f64>> = vec![None; n];
    for edge in &mesh.boundary {
        for &(face, bc) in bcs {
            let Boundary::Fixed(temp) = bc else { continue };
            if edge.face != face {
                continue;
            }
            for node in edge.nodes {
                if let Some(old) = fixed_t[node] {
                    assert!(
                        (old - temp).abs() <= 1e-9,
                        "conflicting fixed temperatures at node {node}: {old} vs {temp}"
                    );
                }
                fixed_t[node] = Some(temp);
            }
        }
    }

    // Lumped convection: each edge of length L gives h·L/2 to each of its nodes.
    // h_diag goes into the matrix; `conv` keeps (node, h·L/2, gas) for the RHS.
    // Fixed nodes are skipped (Dirichlet wins).
    let mut h_diag = vec![0.0; n];
    let mut conv: Vec<(usize, f64, Gas)> = Vec::new();
    for edge in &mesh.boundary {
        for &(face, bc) in bcs {
            let Boundary::Convection { h, gas } = bc else {
                continue;
            };
            if edge.face != face {
                continue;
            }
            let [p, q] = edge.nodes.map(|i| mesh.nodes[i]);
            let w = h * ((q[0] - p[0]).hypot(q[1] - p[1])) / 2.0;
            for node in edge.nodes {
                if fixed_t[node].is_none() {
                    h_diag[node] += w;
                    conv.push((node, w, gas));
                }
            }
        }
    }

    let c = lumped_capacity(mesh, material);
    let k_triplets = assemble_conductivity(mesh, material);

    // A = C/dt + K + H with fixed rows and columns removed (diagonal 1 on fixed nodes).
    // g_i = sum over fixed d of K_id * T_d: constant, moves to the right-hand side.
    let mut a = Vec::with_capacity(k_triplets.len() + n);
    let mut g = vec![0.0; n];
    for &(r, col, v) in &k_triplets {
        if fixed_t[r].is_some() {
            continue;
        }
        match fixed_t[col] {
            Some(td) => g[r] += v * td,
            None => a.push(Triplet::new(r, col, v)),
        }
    }
    for i in 0..n {
        let diag = if fixed_t[i].is_some() {
            1.0
        } else {
            c[i] / dt + h_diag[i]
        };
        a.push(Triplet::new(i, i, diag));
    }
    // Duplicate entries are summed by faer.
    let a =
        SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &a).expect("valid sparse matrix");
    let llt = a
        .sp_cholesky(Side::Lower)
        .expect("system matrix must be symmetric positive definite");

    let mut t: Vec<f64> = (0..n).map(|i| fixed_t[i].unwrap_or(t_initial)).collect();
    for step in 0..steps {
        // Gas at the end of the step (backward Euler).
        let time = (step + 1) as f64 * dt;
        for i in 0..n {
            t[i] = match fixed_t[i] {
                Some(td) => td,
                None => c[i] / dt * t[i] - g[i],
            };
        }
        for &(node, w, gas) in &conv {
            t[node] += w * gas.temperature(time);
        }
        llt.solve_in_place(MatMut::from_column_major_slice_mut(&mut t, n, 1));
        on_step(step + 1, &t);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 0.3;
    const H: f64 = 0.5;
    const NX: usize = 3;
    const NY: usize = 5;
    const EPS: f64 = 1e-12;
    const CONCRETE: Material = Material {
        k: 1.6,
        rho: 2300.0,
        cp: 900.0,
    };

    fn dense(n: usize, triplets: &[(usize, usize, f64)]) -> Vec<Vec<f64>> {
        let mut m = vec![vec![0.0; n]; n];
        for &(r, c, v) in triplets {
            m[r][c] += v;
        }
        m
    }

    #[test]
    fn element_k_right_triangle() {
        let ke = element_conductivity([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], 1.0);
        let expected = [[1.0, -0.5, -0.5], [-0.5, 0.5, 0.0], [-0.5, 0.0, 0.5]];
        for i in 0..3 {
            for j in 0..3 {
                assert!((ke[i][j] - expected[i][j]).abs() < EPS, "K[{i}][{j}]");
            }
        }
    }

    #[test]
    fn element_k_scale_invariant() {
        // In 2D, K does not depend on element size (b·b / A is dimensionless).
        let a = element_conductivity([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], 1.0);
        let b = element_conductivity([[3.0, 7.0], [13.0, 7.0], [3.0, 17.0]], 1.0);
        for i in 0..3 {
            for j in 0..3 {
                assert!((a[i][j] - b[i][j]).abs() < EPS, "K[{i}][{j}]");
            }
        }
    }

    #[test]
    #[should_panic(expected = "triangle must be counter-clockwise with positive area")]
    fn clockwise_triangle_panics() {
        element_conductivity([[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]], 1.0);
    }

    #[test]
    fn global_k_properties() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let n = m.nodes.len();
        let triplets = assemble_conductivity(&m, &CONCRETE);
        assert_eq!(triplets.len(), 9 * m.triangles.len());
        let k = dense(n, &triplets);
        for (i, row) in k.iter().enumerate() {
            assert!(row[i] > 0.0, "diagonal {i}");
            let row_sum: f64 = row.iter().sum();
            assert!(row_sum.abs() < 1e-9, "row {i} sums to {row_sum}");
            for (j, v) in row.iter().enumerate() {
                assert!((v - k[j][i]).abs() < 1e-9, "asymmetry ({i},{j})");
            }
        }
    }

    #[test]
    fn global_k_scales_with_conductivity_and_matches_stencil() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let n = m.nodes.len();
        let k1 = dense(n, &assemble_conductivity(&m, &CONCRETE));
        let double = Material {
            k: 2.0 * CONCRETE.k,
            ..CONCRETE
        };
        let k2 = dense(n, &assemble_conductivity(&m, &double));
        for i in 0..n {
            for j in 0..n {
                assert!((k2[i][j] - 2.0 * k1[i][j]).abs() < 1e-9, "({i},{j})");
            }
        }
        // On a structured right-triangle mesh T3 reduces to the 5-point
        // finite-difference stencil: diagonal = 2k (hx/hy + hy/hx).
        let (hx, hy) = (W / NX as f64, H / NY as f64);
        let i = (NX + 1) + 1;
        let expected = 2.0 * CONCRETE.k * (hx / hy + hy / hx);
        assert!((k1[i][i] - expected).abs() < 1e-9, "diag {}", k1[i][i]);
    }

    #[test]
    fn patch_test_linear_field() {
        // Linear fields are reproduced exactly by T3 (the classic patch test):
        // with T = a + bx + cy, K·T must vanish at every interior node.
        let m = Mesh::rectangle(W, H, NX, NY);
        let n = m.nodes.len();
        let k = dense(n, &assemble_conductivity(&m, &CONCRETE));
        let t: Vec<f64> = m
            .nodes
            .iter()
            .map(|p| 20.0 + 300.0 * p[0] - 150.0 * p[1])
            .collect();
        for (i, p) in m.nodes.iter().enumerate() {
            let interior = p[0] > EPS && (W - p[0]) > EPS && p[1] > EPS && (H - p[1]) > EPS;
            if interior {
                let r: f64 = (0..n).map(|j| k[i][j] * t[j]).sum();
                assert!(r.abs() < 1e-9, "node {i}: residual {r}");
            }
        }
    }

    #[test]
    fn lumped_capacity_values() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let c = lumped_capacity(&m, &CONCRETE);
        let rc = CONCRETE.rho * CONCRETE.cp;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9 * b.abs();
        let a_e = W * H / (2.0 * (NX * NY) as f64);

        assert!(close(c.iter().sum::<f64>(), rc * W * H));
        // interior node: 6 triangles x A/3 = one full cell
        let interior = (NX + 1) + 1;
        assert!(close(c[interior], rc * (W / NX as f64) * (H / NY as f64)));
        // The single diagonal makes the corners asymmetric: (0,0) and (nx,ny)
        // touch 2 triangles, (nx,0) and (0,ny) touch only 1.
        assert!(close(c[0], 2.0 * rc * a_e / 3.0));
        assert!(close(c[c.len() - 1], 2.0 * rc * a_e / 3.0));
        assert!(close(c[NX], rc * a_e / 3.0));
        assert!(close(c[NY * (NX + 1)], rc * a_e / 3.0));
    }

    #[test]
    fn uniform_insulated_stays_uniform() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let t = solve(&m, &CONCRETE, 20.0, &[], 60.0, 10, |_, _| {});
        assert!(t.iter().all(|v| (v - 20.0).abs() < 1e-9));
    }

    #[test]
    fn uniform_all_fixed_same_stays_uniform() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let all = [
            (Face::Left, Boundary::Fixed(20.0)),
            (Face::Right, Boundary::Fixed(20.0)),
            (Face::Top, Boundary::Fixed(20.0)),
            (Face::Bottom, Boundary::Fixed(20.0)),
        ];
        let t = solve(&m, &CONCRETE, 20.0, &all, 60.0, 10, |_, _| {});
        assert!(t.iter().all(|v| (v - 20.0).abs() < 1e-9));
    }

    #[test]
    fn fixed_nodes_hold_value() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let t = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, Boundary::Fixed(1000.0))],
            60.0,
            5,
            |_, _| {},
        );
        for j in 0..=NY {
            assert!((t[j * (NX + 1)] - 1000.0).abs() < 1e-9, "row {j}");
        }
    }

    fn strip() -> (Mesh, Vec<f64>) {
        let m = Mesh::rectangle(0.3, 0.01, 30, 1);
        let fixed = [
            (Face::Left, Boundary::Fixed(1000.0)),
            (Face::Right, Boundary::Fixed(20.0)),
        ];
        let t = solve(&m, &CONCRETE, 20.0, &fixed, 3600.0 / 60.0, 60, |_, _| {});
        (m, t)
    }

    #[test]
    fn strip_matches_thermal1d() {
        // On right triangles the diagonal edge has zero conductivity coupling,
        // so T3 reduces to the 5-point stencil, and top/bottom masses are equal
        // per column: identical to the 1D finite-difference solver.
        let (_, t) = strip();
        let slab = crate::thermal1d::Slab {
            material: CONCRETE,
            length: 0.3,
            nodes: 31,
        };
        let t1 = crate::thermal1d::solve(&slab, 20.0, 1000.0, 20.0, 3600.0 / 60.0, 60);
        let mut max_diff: f64 = 0.0;
        for j in 0..2 {
            for i in 0..31 {
                max_diff = max_diff.max((t[j * 31 + i] - t1[i]).abs());
            }
        }
        assert!(max_diff < 1e-9, "max diff {max_diff}");
    }

    #[test]
    fn strip_matches_semi_infinite_erfc() {
        // Measured max error: 2.40 °C (same as M0 1D); strip vs 1D differs by 1.9e-12.
        let (m, t) = strip();
        let alpha = CONCRETE.diffusivity();
        let max_err = m
            .nodes
            .iter()
            .zip(&t)
            .map(|(p, v)| {
                let exact = 20.0 + 980.0 * libm::erfc(p[0] / (2.0 * (alpha * 3600.0).sqrt()));
                (v - exact).abs()
            })
            .fold(0.0, f64::max);
        assert!(max_err < 3.0, "max error {max_err}");
    }

    #[test]
    #[should_panic(expected = "conflicting fixed temperatures")]
    fn conflicting_corner_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        solve(
            &m,
            &CONCRETE,
            20.0,
            &[
                (Face::Left, Boundary::Fixed(1000.0)),
                (Face::Bottom, Boundary::Fixed(20.0)),
            ],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "dt must be finite and positive")]
    fn non_positive_dt_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        solve(&m, &CONCRETE, 20.0, &[], 0.0, 1, |_, _| {});
    }

    fn hot(h: f64) -> Boundary {
        Boundary::Convection {
            h,
            gas: Gas::Constant(1000.0),
        }
    }

    /// Strip with a convective left face and everything else insulated, after 1 h.
    fn convective_strip(left: Boundary) -> (Mesh, Vec<f64>) {
        let m = Mesh::rectangle(0.3, 0.01, 30, 1);
        let t = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, left)],
            60.0,
            60,
            |_, _| {},
        );
        (m, t)
    }

    #[test]
    fn convection_zero_flux_at_equal_temperatures() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let b = Boundary::Convection {
            h: 25.0,
            gas: Gas::Constant(300.0),
        };
        let all = [
            (Face::Left, b),
            (Face::Right, b),
            (Face::Top, b),
            (Face::Bottom, b),
        ];
        let t = solve(&m, &CONCRETE, 300.0, &all, 60.0, 20, |_, _| {});
        assert!(t.iter().all(|v| (v - 300.0).abs() < 1e-9));
    }

    #[test]
    fn convection_heats_toward_gas() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let t = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot(25.0))],
            60.0,
            30,
            |_, _| {},
        );
        assert!(t.iter().all(|&v| v >= 20.0 - 1e-9));
        for j in 0..=NY {
            let row = j * (NX + 1);
            assert!(t[row] > t[row + 1] && t[row + 1] > t[row + NX], "row {j}");
            assert!(t[row] > 20.0);
        }
    }

    #[test]
    fn strip_matches_semi_infinite_convection() {
        // Incropera 6th ed., §5.7, semi-infinite solid, case 3 (surface convection):
        // (T - Ti)/(Tinf - Ti) = erfc(eta) - exp(h x/k + h² α t/k²) · erfc(eta + h √(α t)/k).
        // The product exp(.)·erfc(.) can overflow for large h√(αt)/k; here the
        // exponent is small (h x/k <= 4.7), so it is safe.
        // Measured max error: 1.57 °C (0.16 % of ΔT = 980 °C).
        let (m, t) = convective_strip(hot(25.0));
        let (h, k) = (25.0, CONCRETE.k);
        let at = CONCRETE.diffusivity() * 3600.0;
        let max_err = m
            .nodes
            .iter()
            .zip(&t)
            .map(|(p, v)| {
                let eta = p[0] / (2.0 * at.sqrt());
                let frac = libm::erfc(eta)
                    - (h * p[0] / k + h * h * at / (k * k)).exp()
                        * libm::erfc(eta + h * at.sqrt() / k);
                (v - (20.0 + 980.0 * frac)).abs()
            })
            .fold(0.0, f64::max);
        assert!(max_err < 2.0, "max error {max_err}");
    }

    #[test]
    fn large_h_approaches_fixed() {
        // Measured max difference: 0.0168 °C.
        let (_, conv) = convective_strip(hot(1e6));
        let (_, fixed) = convective_strip(Boundary::Fixed(1000.0));
        let max_diff = conv
            .iter()
            .zip(&fixed)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(max_diff < 0.021, "max diff {max_diff}");
    }

    #[test]
    fn fixed_wins_over_convection_at_shared_node() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let bcs = [
            (Face::Left, Boundary::Fixed(500.0)),
            (Face::Bottom, hot(25.0)),
        ];
        let t = solve(&m, &CONCRETE, 20.0, &bcs, 60.0, 10, |_, _| {});
        assert_eq!(t[0], 500.0);
    }

    #[test]
    fn gas_evaluated_at_end_of_step() {
        // Backward Euler evaluates the gas at t_{n+1} = dt; evaluating at t_n
        // would give a 20 °C gas on the first step and fail.
        let m = Mesh::rectangle(W, H, NX, NY);
        let run = |gas: Gas| {
            let left = Boundary::Convection { h: 25.0, gas };
            solve(
                &m,
                &CONCRETE,
                20.0,
                &[(Face::Left, left)],
                60.0,
                1,
                |_, _| {},
            )
        };
        let iso = run(Gas::Iso834);
        let constant = run(Gas::Constant(Gas::Iso834.temperature(60.0)));
        assert!(iso.iter().zip(&constant).all(|(a, b)| (a - b).abs() < 1e-9));
        assert!(iso.iter().any(|&v| v > 20.0 + 1e-6));
    }

    #[test]
    fn iso834_corner_asymmetry_converges() {
        // The single rising diagonal gives lumped corner masses hx*hy/3 at (0,0),(W,H)
        // and hx*hy/6 at (W,0),(0,H). This corner discretization error converges
        // ~O(h^1.7). Transpose symmetry T(i,j) = T(j,i) holds to ~1e-12. A
        // quadrant-symmetric mesh removes the asymmetry but not the corner error
        // (corners ~7 °C cold at 12x12 vs refined ~696.1 °C); a checkerboard split makes
        // interior lumped masses alternate 2/3 and 4/3 of hx*hy, breaking the FD equivalence.
        // Measured max |T(i,j) - T(n-i,j)| [°C]: 10.047 (n=12), 3.259 (n=24), 1.032 (n=48).
        let b = Boundary::Convection {
            h: 25.0,
            gas: Gas::Iso834,
        };
        let all = [
            (Face::Left, b),
            (Face::Right, b),
            (Face::Top, b),
            (Face::Bottom, b),
        ];
        let asym = |n: usize| {
            let m = Mesh::rectangle(0.3, 0.3, n, n);
            let t = solve(&m, &CONCRETE, 20.0, &all, 30.0, 120, |_, _| {});
            let mut max_asym: f64 = 0.0;
            for j in 0..=n {
                for i in 0..=n {
                    let d = (t[j * (n + 1) + i] - t[j * (n + 1) + (n - i)]).abs();
                    max_asym = max_asym.max(d);
                }
            }
            max_asym
        };
        let (a12, a24, a48) = (asym(12), asym(24), asym(48));
        assert!(a12 < 12.6, "n=12 asymmetry {a12}");
        assert!(a12 / a24 > 2.5, "ratio 12/24 = {}", a12 / a24);
        assert!(a24 / a48 > 2.5, "ratio 24/48 = {}", a24 / a48);
    }

    #[test]
    #[should_panic(expected = "h must be finite and positive")]
    fn zero_h_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot(0.0))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "h must be finite and positive")]
    fn nan_h_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot(f64::NAN))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "face listed twice")]
    fn duplicate_face_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let bcs = [(Face::Left, hot(25.0)), (Face::Left, Boundary::Fixed(20.0))];
        solve(&m, &CONCRETE, 20.0, &bcs, 60.0, 1, |_, _| {});
    }

    #[test]
    fn observer_called_once_per_step() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let mut calls = Vec::new();
        solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot(25.0))],
            60.0,
            7,
            |n, f| {
                assert_eq!(f.len(), m.nodes.len());
                calls.push(n);
            },
        );
        assert_eq!(calls, (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn observer_last_field_equals_result() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let mut last = Vec::new();
        let t = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot(25.0))],
            60.0,
            5,
            |_, f| {
                last = f.to_vec();
            },
        );
        assert_eq!(last, t);
    }
}
