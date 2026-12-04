//! 2D transient conduction on T3 (linear triangle) meshes.
//!
//! Plane problem: all quantities are per metre of depth out of plane.
//! SI units, temperatures in °C.
//!
//! Time stepping is backward Euler: (C/dt + K + H)·T_new = C/dt·T_old + f,
//! where H and f come from the exposed faces. The net flux into the body is
//! convection plus radiation to the gas (EN 1991-1-2 §3.1):
//! q = h·(T_gas − T) + ε·σ·(T_gas_K⁴ − T_K⁴), with temperatures in kelvin
//! inside the fourth powers.
//!
//! Radiation is linearised with the secant coefficient
//! h_r = ε·σ·(Tg² + T²)·(Tg + T) (kelvin), so that q = (h + h_r)·(T_gas − T)
//! exactly. Both terms are lumped per edge: (h + h_r)·L/2 on the diagonal of
//! each edge node and (h + h_r)·L/2·T_gas(t_new) on the right-hand side. Since
//! h_r depends on the unknown T, each step is solved by Picard iteration: start
//! from the previous step's field, rebuild the diagonal with h_r at the current
//! iterate, solve, repeat until the largest change of a free node is below
//! [`PICARD_TOL`]. The C/dt·T_old term always uses the previous *converged*
//! step, never the iterate. Without radiation the matrix is constant, so it is
//! factorized once and there is no iteration.
//!
//! Fixed temperatures (Dirichlet) are imposed by symmetric elimination and win
//! over convection at shared nodes. The matrix is symmetric positive definite
//! (sparse Cholesky from `faer`); between Picard iterations only the diagonal
//! changes, so the symbolic analysis is computed once and reused.

use crate::fire::Gas;
use crate::material::Material;
use crate::mesh::{Face, Mesh};
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};
use faer::sparse::{SparseColMat, Triplet};
use faer::{MatMut, Side};

/// Picard convergence tolerance on the largest nodal change between iterations [°C].
pub const PICARD_TOL: f64 = 0.01;
/// Maximum number of Picard iterations (linear solves) per time step.
pub const PICARD_MAX_ITER: usize = 50;
/// Stefan-Boltzmann constant [W/(m²·K⁴)] (EN 1991-1-2 §3.1).
const STEFAN_BOLTZMANN: f64 = 5.67e-8;
/// Offset from °C to K [K].
const KELVIN: f64 = 273.15;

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
    /// Convection and radiation to the gas (Robin / nonlinear):
    /// q = h·(T_gas − T) + ε·σ·(T_gas_K⁴ − T_K⁴), EN 1991-1-2 §3.1
    Convection {
        /// Heat transfer coefficient [W/(m²·K)]
        h: f64,
        /// Surface emissivity [-], in 0..=1; 0 means no radiation
        emissivity: f64,
        /// Gas temperature curve [°C]
        gas: Gas,
    },
}

/// Error returned by [`solve`].
#[derive(Debug, Clone, PartialEq)]
pub enum SolveError {
    /// Picard iteration did not converge within the iteration limit.
    NotConverged {
        /// Time step that failed, 1-based like the `on_step` argument
        step: usize,
        /// Linear solves done in that step
        iterations: usize,
        /// Largest nodal change in the last iteration [°C]
        max_change: f64,
    },
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::NotConverged {
                step,
                iterations,
                max_change,
            } => write!(
                f,
                "Picard iteration did not converge at step {step} after {iterations} iterations \
                 (last change {max_change:.3e} °C)"
            ),
        }
    }
}

impl std::error::Error for SolveError {}

/// Time stepping and Picard controls for [`solve_with`].
struct Controls {
    /// Time step [s]
    dt: f64,
    /// Number of steps
    steps: usize,
    /// Picard tolerance [°C]
    tol: f64,
    /// Maximum Picard iterations per step
    max_iter: usize,
    /// Run the Picard loop even when no face radiates (tests)
    force_picard: bool,
}

/// One edge node of a convective face: lumped weight and film parameters.
struct Lump {
    /// Node index
    node: usize,
    /// Half the edge length, L/2 [m]
    w: f64,
    /// Convection coefficient [W/(m²·K)]
    h: f64,
    /// Emissivity [-]
    emissivity: f64,
    /// Gas temperature curve [°C]
    gas: Gas,
}

/// Secant radiation coefficient ε·σ·(Tg² + T²)·(Tg + T) [W/(m²·K)], temperatures in °C.
fn radiative_h(emissivity: f64, t_gas: f64, t: f64) -> f64 {
    let (g, s) = (t_gas + KELVIN, t + KELVIN);
    emissivity * STEFAN_BOLTZMANN * (g * g + s * s) * (g + s)
}

/// Transient conduction with convection and radiation faces; returns nodal
/// temperatures [°C] after `steps` backward-Euler steps of size `dt` [s].
///
/// `t_initial`: initial uniform temperature [°C].
/// `bcs`: boundary condition per face; faces not listed are insulated, and a
/// face may be listed only once. At a node shared by a fixed and a convective
/// face, the fixed temperature wins.
///
/// `on_step` is called once after each completed (converged) step with `n` =
/// number of completed steps (`1..=steps`) and the field at time `n·dt` [°C].
/// It is never called with the initial field (frame 0 is the caller's job) and
/// is called exactly `steps` times.
///
/// Returns [`SolveError::NotConverged`] if the Picard iteration (needed only
/// when some face has emissivity > 0) exceeds [`PICARD_MAX_ITER`] solves in a
/// step. Invalid input panics.
pub fn solve(
    mesh: &Mesh,
    material: &Material,
    t_initial: f64,
    bcs: &[(Face, Boundary)],
    dt: f64,
    steps: usize,
    on_step: impl FnMut(usize, &[f64]),
) -> Result<Vec<f64>, SolveError> {
    let ctl = Controls {
        dt,
        steps,
        tol: PICARD_TOL,
        max_iter: PICARD_MAX_ITER,
        force_picard: false,
    };
    solve_with(mesh, material, t_initial, bcs, ctl, on_step).map(|(t, _)| t)
}

/// [`solve`] with explicit controls; also returns the largest number of linear
/// solves needed by any step (1 on the linear path).
fn solve_with(
    mesh: &Mesh,
    material: &Material,
    t_initial: f64,
    bcs: &[(Face, Boundary)],
    ctl: Controls,
    mut on_step: impl FnMut(usize, &[f64]),
) -> Result<(Vec<f64>, usize), SolveError> {
    let Controls { dt, steps, .. } = ctl;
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
    let mut radiates = false;
    for (i, (face, bc)) in bcs.iter().enumerate() {
        assert!(
            bcs[..i].iter().all(|(f, _)| f != face),
            "face listed twice: {face:?}"
        );
        match *bc {
            Boundary::Fixed(t) => assert!(t.is_finite(), "fixed temperatures must be finite"),
            Boundary::Convection { h, emissivity, gas } => {
                assert!(
                    h.is_finite() && h > 0.0,
                    "h must be finite and positive, got {h}"
                );
                assert!(
                    emissivity.is_finite() && (0.0..=1.0).contains(&emissivity),
                    "emissivity must be in [0, 1], got {emissivity}"
                );
                radiates |= emissivity > 0.0;
                if let Gas::Constant(t) = gas {
                    assert!(t.is_finite(), "gas temperature must be finite");
                }
            }
        }
    }
    if radiates {
        let above = |t: f64| t > -KELVIN;
        assert!(above(t_initial), "t_initial must be above absolute zero");
        for (_, bc) in bcs {
            match *bc {
                Boundary::Fixed(t) => {
                    assert!(above(t), "fixed temperature must be above absolute zero")
                }
                Boundary::Convection {
                    gas: Gas::Constant(t),
                    ..
                } => assert!(above(t), "gas temperature must be above absolute zero"),
                Boundary::Convection { .. } => {}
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
    // h_diag is the convective (constant) part of the matrix diagonal; `lumps`
    // keeps the per-node data for the radiative part and the RHS.
    // Fixed nodes are skipped (Dirichlet wins).
    let mut h_diag = vec![0.0; n];
    let mut lumps: Vec<Lump> = Vec::new();
    for edge in &mesh.boundary {
        for &(face, bc) in bcs {
            let Boundary::Convection { h, emissivity, gas } = bc else {
                continue;
            };
            if edge.face != face {
                continue;
            }
            let [p, q] = edge.nodes.map(|i| mesh.nodes[i]);
            let w = (q[0] - p[0]).hypot(q[1] - p[1]) / 2.0;
            for node in edge.nodes {
                if fixed_t[node].is_none() {
                    h_diag[node] += h * w;
                    lumps.push(Lump {
                        node,
                        w,
                        h,
                        emissivity,
                        gas,
                    });
                }
            }
        }
    }
    let nonlinear = ctl.force_picard || lumps.iter().any(|l| l.emissivity > 0.0);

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
    // Diagonal without radiation; Picard adds h_r·L/2 on top of it.
    let base_diag: Vec<f64> = (0..n)
        .map(|i| {
            if fixed_t[i].is_some() {
                1.0
            } else {
                c[i] / dt + h_diag[i]
            }
        })
        .collect();
    for (i, &d) in base_diag.iter().enumerate() {
        a.push(Triplet::new(i, i, d));
    }
    // Duplicate entries are summed by faer.
    let mut a =
        SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &a).expect("valid sparse matrix");
    // Position of each diagonal entry in the value array, to update it in place.
    let diag_pos: Vec<usize> = {
        let sym = a.symbolic();
        (0..n)
            .map(|i| {
                let range = sym.col_ptr()[i]..sym.col_ptr()[i + 1];
                range.start
                    + sym.row_idx()[range]
                        .iter()
                        .position(|&r| r == i)
                        .expect("diagonal entry")
            })
            .collect()
    };
    // Diagonal values without radiation (K and C/dt and convection summed).
    let diag_base: Vec<f64> = diag_pos.iter().map(|&p| a.val()[p]).collect();
    // The sparsity pattern never changes, so the symbolic analysis is done once.
    let symbolic = SymbolicLlt::try_new(a.symbolic(), Side::Lower)
        .expect("system matrix must be symmetric positive definite");
    let factor = |a: &SparseColMat<usize, f64>| {
        Llt::try_new_with_symbolic(symbolic.clone(), a.as_ref(), Side::Lower)
            .expect("system matrix must be symmetric positive definite")
    };
    let mut llt = factor(&a);

    // `t` is the previous converged step Tⁿ; `iterate` is the Picard iterate T^(k).
    let mut t: Vec<f64> = (0..n).map(|i| fixed_t[i].unwrap_or(t_initial)).collect();
    let mut iterate = t.clone();
    let mut base = vec![0.0; n];
    let mut x = vec![0.0; n];
    let mut radiative = vec![0.0; n];
    let mut max_iterations = 0;
    for step in 0..steps {
        // Gas at the end of the step (backward Euler).
        let time = (step + 1) as f64 * dt;
        let t_gas: Vec<f64> = lumps.iter().map(|l| l.gas.temperature(time)).collect();
        // C/dt·Tⁿ − g, from the previous converged step only.
        for i in 0..n {
            base[i] = match fixed_t[i] {
                Some(td) => td,
                None => c[i] / dt * t[i] - g[i],
            };
        }
        iterate.copy_from_slice(&t);
        let mut iterations = 0;
        loop {
            iterations += 1;
            x.copy_from_slice(&base);
            radiative.fill(0.0);
            for (l, &tg) in lumps.iter().zip(&t_gas) {
                let h_r = if l.emissivity > 0.0 {
                    radiative_h(l.emissivity, tg, iterate[l.node])
                } else {
                    0.0
                };
                x[l.node] += (l.h + h_r) * l.w * tg;
                radiative[l.node] += h_r * l.w;
            }
            if nonlinear {
                // Only the diagonal changes: update it in place and refactor.
                let val = a.val_mut();
                for i in 0..n {
                    val[diag_pos[i]] = diag_base[i] + radiative[i];
                }
                llt = factor(&a);
            }
            llt.solve_in_place(MatMut::from_column_major_slice_mut(&mut x, n, 1));
            if !nonlinear {
                iterate.copy_from_slice(&x);
                break;
            }
            let max_change = (0..n)
                .filter(|&i| fixed_t[i].is_none())
                .map(|i| (x[i] - iterate[i]).abs())
                .fold(0.0, f64::max);
            iterate.copy_from_slice(&x);
            if max_change < ctl.tol {
                break;
            }
            if iterations >= ctl.max_iter {
                return Err(SolveError::NotConverged {
                    step: step + 1,
                    iterations,
                    max_change,
                });
            }
        }
        max_iterations = max_iterations.max(iterations);
        t.copy_from_slice(&iterate);
        on_step(step + 1, &t);
    }
    Ok((t, max_iterations))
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
        let t = solve(&m, &CONCRETE, 20.0, &[], 60.0, 10, |_, _| {}).unwrap();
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
        let t = solve(&m, &CONCRETE, 20.0, &all, 60.0, 10, |_, _| {}).unwrap();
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
        )
        .unwrap();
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
        let t = solve(&m, &CONCRETE, 20.0, &fixed, 3600.0 / 60.0, 60, |_, _| {}).unwrap();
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
        )
        .unwrap();
    }

    #[test]
    #[should_panic(expected = "dt must be finite and positive")]
    fn non_positive_dt_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        solve(&m, &CONCRETE, 20.0, &[], 0.0, 1, |_, _| {}).unwrap();
    }

    fn hot(h: f64) -> Boundary {
        Boundary::Convection {
            h,
            emissivity: 0.0,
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
        )
        .unwrap();
        (m, t)
    }

    #[test]
    fn convection_zero_flux_at_equal_temperatures() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let b = Boundary::Convection {
            h: 25.0,
            emissivity: 0.0,
            gas: Gas::Constant(300.0),
        };
        let all = [
            (Face::Left, b),
            (Face::Right, b),
            (Face::Top, b),
            (Face::Bottom, b),
        ];
        let t = solve(&m, &CONCRETE, 300.0, &all, 60.0, 20, |_, _| {}).unwrap();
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
        )
        .unwrap();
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
        let t = solve(&m, &CONCRETE, 20.0, &bcs, 60.0, 10, |_, _| {}).unwrap();
        assert_eq!(t[0], 500.0);
    }

    #[test]
    fn gas_evaluated_at_end_of_step() {
        // Backward Euler evaluates the gas at t_{n+1} = dt; evaluating at t_n
        // would give a 20 °C gas on the first step and fail.
        let m = Mesh::rectangle(W, H, NX, NY);
        let run = |gas: Gas| {
            let left = Boundary::Convection {
                h: 25.0,
                emissivity: 0.0,
                gas,
            };
            solve(
                &m,
                &CONCRETE,
                20.0,
                &[(Face::Left, left)],
                60.0,
                1,
                |_, _| {},
            )
            .unwrap()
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
            emissivity: 0.0,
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
            let t = solve(&m, &CONCRETE, 20.0, &all, 30.0, 120, |_, _| {}).unwrap();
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
        )
        .unwrap();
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
        )
        .unwrap();
    }

    #[test]
    #[should_panic(expected = "face listed twice")]
    fn duplicate_face_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let bcs = [(Face::Left, hot(25.0)), (Face::Left, Boundary::Fixed(20.0))];
        solve(&m, &CONCRETE, 20.0, &bcs, 60.0, 1, |_, _| {}).unwrap();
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
        )
        .unwrap();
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
        )
        .unwrap();
        assert_eq!(last, t);
    }

    // ---- Radiation + Picard (PYRO-6) ----

    fn rad(h: f64, emissivity: f64, gas: Gas) -> Boundary {
        Boundary::Convection { h, emissivity, gas }
    }

    fn all_faces(b: Boundary) -> [(Face, Boundary); 4] {
        [
            (Face::Left, b),
            (Face::Right, b),
            (Face::Top, b),
            (Face::Bottom, b),
        ]
    }

    fn ctl(dt: f64, steps: usize, max_iter: usize, force_picard: bool) -> Controls {
        Controls {
            dt,
            steps,
            tol: PICARD_TOL,
            max_iter,
            force_picard,
        }
    }

    #[test]
    fn radiation_zero_flux_at_equal_temperatures() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let b = rad(25.0, 0.7, Gas::Constant(300.0));
        let t = solve(&m, &CONCRETE, 300.0, &all_faces(b), 60.0, 20, |_, _| {}).unwrap();
        assert!(t.iter().all(|v| (v - 300.0).abs() < 1e-9));
    }

    #[test]
    fn radiation_flux_direction() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let hot_gas = rad(25.0, 0.7, Gas::Constant(1000.0));
        let t = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, hot_gas)],
            60.0,
            30,
            |_, _| {},
        )
        .unwrap();
        assert!(t.iter().all(|&v| v >= 20.0 - 1e-9));
        assert!(t[0] > 20.0);
        let cold_gas = rad(25.0, 0.7, Gas::Constant(20.0));
        let t = solve(
            &m,
            &CONCRETE,
            500.0,
            &[(Face::Left, cold_gas)],
            60.0,
            30,
            |_, _| {},
        )
        .unwrap();
        assert!(t.iter().all(|&v| v <= 500.0 + 1e-9));
        assert!(t[0] < 500.0);
    }

    #[test]
    fn steady_radiation_matches_hand_calculation() {
        // Left face: h = 25, ε = 0.7, gas 1000 °C; right face fixed 20 °C; k = 1.6, L = 0.05 m.
        // Steady state: k/L·(Ts − 20) = h·(1000 − Ts) + ε·σ·(1273.15⁴ − (Ts + 273.15)⁴)
        // Bisection gives Ts = 910.857 °C (q = 28.5 kW/m²). T3 reproduces the linear
        // profile exactly, so only the Picard tolerance remains.
        // Measured T_left = 910.85736 °C, error 3.6e-4 °C (the reference is rounded to
        // 1e-3, which dominates); bound 1e-3.
        let m = Mesh::rectangle(0.05, 0.01, 20, 1);
        let bcs = [
            (Face::Left, rad(25.0, 0.7, Gas::Constant(1000.0))),
            (Face::Right, Boundary::Fixed(20.0)),
        ];
        let t = solve(&m, &CONCRETE, 20.0, &bcs, 1e9, 3, |_, _| {}).unwrap();
        let err = (t[0] - 910.857).abs();
        assert!(err < 1e-3, "T_left = {}, error {err}", t[0]);
    }

    #[test]
    fn radiation_heats_faster_than_convection_alone() {
        let m = Mesh::rectangle(0.3, 0.01, 30, 1);
        let run = |emissivity: f64| {
            let bcs = [(Face::Left, rad(25.0, emissivity, Gas::Iso834))];
            solve(&m, &CONCRETE, 20.0, &bcs, 30.0, 60, |_, _| {}).unwrap()
        };
        let (with, without) = (run(0.7), run(0.0));
        assert!(with[0] > without[0] + 1.0, "{} vs {}", with[0], without[0]);
    }

    #[test]
    fn picard_path_matches_linear_shortcut() {
        // Forcing the Picard loop with ε = 0 must reproduce the linear shortcut. It
        // fails if the RHS used the iterate instead of Tⁿ (C/dt·T^(k) would be
        // added once per iteration). Measured max diff: 0 (same matrix, same RHS, bit-identical); bound 1e-6.
        let m = Mesh::rectangle(0.3, 0.01, 30, 1);
        let bcs = [(Face::Left, hot(25.0))];
        let linear = solve(&m, &CONCRETE, 20.0, &bcs, 60.0, 60, |_, _| {}).unwrap();
        let (picard, iters) = solve_with(
            &m,
            &CONCRETE,
            20.0,
            &bcs,
            ctl(60.0, 60, 50, true),
            |_, _| {},
        )
        .unwrap();
        let max_diff = linear
            .iter()
            .zip(&picard)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(max_diff < 1e-6, "max diff {max_diff}");
        assert_eq!(iters, 2, "second solve confirms convergence");
    }

    #[test]
    fn non_convergence_returns_err() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let bcs = [(Face::Left, rad(25.0, 0.7, Gas::Constant(1000.0)))];
        let r = solve_with(&m, &CONCRETE, 20.0, &bcs, ctl(60.0, 5, 1, false), |_, _| {});
        assert!(
            matches!(
                r,
                Err(SolveError::NotConverged {
                    step: 1,
                    iterations: 1,
                    ..
                })
            ),
            "{r:?}"
        );
        assert!(r.unwrap_err().to_string().contains("did not converge"));
    }

    #[test]
    #[should_panic(expected = "emissivity must be in [0, 1]")]
    fn negative_emissivity_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, rad(25.0, -0.1, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "emissivity must be in [0, 1]")]
    fn emissivity_above_one_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, rad(25.0, 1.1, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "emissivity must be in [0, 1]")]
    fn nan_emissivity_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve(
            &m,
            &CONCRETE,
            20.0,
            &[(Face::Left, rad(25.0, f64::NAN, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "above absolute zero")]
    fn below_absolute_zero_panics_with_radiation() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve(
            &m,
            &CONCRETE,
            -300.0,
            &[(Face::Left, rad(25.0, 0.7, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    fn app_case_picard_iterations() {
        // 120 min ISO 834 on the app mesh (300x500 mm, 10 mm cells, dt 30 s), three
        // exposed faces and the top at 20 °C, all with ε = 0.7. Prints wall time.
        // Measured max Picard iterations per step is 5; the assert guards the
        // convergence margin against PICARD_MAX_ITER (50).
        let m = Mesh::rectangle(0.3, 0.5, 30, 50);
        let fire = rad(25.0, 0.7, Gas::Iso834);
        let amb = rad(4.0, 0.7, Gas::Constant(20.0));
        let bcs = [
            (Face::Bottom, fire),
            (Face::Left, fire),
            (Face::Right, fire),
            (Face::Top, amb),
        ];
        let start = std::time::Instant::now();
        let (_, iters) = solve_with(
            &m,
            &CONCRETE,
            20.0,
            &bcs,
            ctl(30.0, 240, 50, false),
            |_, _| {},
        )
        .unwrap();
        eprintln!(
            "app case: {:?}, max Picard iterations per step = {iters}",
            start.elapsed()
        );
        assert!(iters <= 6, "max Picard iterations {iters}");
    }
}
