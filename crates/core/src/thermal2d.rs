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
//! step, never the iterate. With a constant material and no radiation the
//! matrix is constant, so it is factorized once and there is no iteration.
//!
//! Temperature-dependent materials ([`Thermal`]) add two nonlinearities to the
//! same Picard loop. Conductivity is evaluated per element at the mean of its
//! three nodal temperatures of the iterate. For parametric fires, use the mean
//! of the nodal maxima including the trial temperatures instead.
//! First heating uses the enthalpy secant:
//! with H(T) = ∫ ρ·cp dθ from 20 °C, c_eff = (H(T^(k)) − H(Tⁿ)) / (T^(k) − Tⁿ),
//! and the step reads c_eff·(Tⁿ⁺¹ − Tⁿ)/dt + K(T)·Tⁿ⁺¹ = f. A node that jumps
//! over the moisture peak of EN 1992-1-2 then takes exactly the latent energy,
//! whatever the step size. The right-hand side is c_eff/dt·Tⁿ (never the iterate).
//!
//! Fixed temperatures (Dirichlet) are imposed by symmetric elimination and win
//! over convection at shared nodes. The matrix is symmetric positive definite
//! (sparse Cholesky from `faer`). Its sparsity pattern never changes, so the
//! symbolic analysis is computed once and reused; every Picard iteration
//! rewrites all values in place and refactors numerically.

use crate::fire::Gas;
use crate::material::{Material, Thermal};
use crate::mesh::Mesh;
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
    /// The system matrix could not be factorized: round-off left it not positive definite.
    NotPositiveDefinite,
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::NotPositiveDefinite => {
                write!(f, "the system matrix is not positive definite")
            }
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

/// Result of [`solve`]: final field and per-node maximum temperature.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Nodal temperatures at the end [°C]
    pub t: Vec<f64>,
    /// Highest temperature each node reached, initial field included [°C]
    pub t_max: Vec<f64>,
}

/// Enthalpy range covered by the table: lower end [°C], below 20 °C where properties are constant.
const H_LO: f64 = -274.0;
/// Enthalpy range covered by the table: upper end [°C].
const H_HI: f64 = 1200.0;

/// Enthalpy from 20 °C, tabulated every 1 °C. Integrating ρ·cp gives energy
/// per volume [J/m³], while integrating spent cp gives energy per mass [J/kg].
///
/// Built with the cell-midpoint rule from [`Thermal`]: each 1 °C cell adds
/// the midpoint capacity. That is exact for piecewise-constant capacity and has
/// O(1 °C²) error on smooth pieces; a jump (EC2 cp at 100 °C) on an integer
/// temperature falls on a cell edge and is integrated exactly, where the
/// trapezoid would average the two sides. Linear interpolation inside the
/// table, and beyond both ends a line with the end capacity.
struct Enthalpy {
    /// Energy at `H_LO + i` [J/m³ or J/kg]
    table: Vec<f64>,
    /// Lower capacity [J/(m³·K) or J/(kg·K)]
    slope_lo: f64,
    /// Upper capacity [J/(m³·K) or J/(kg·K)]
    slope_hi: f64,
}

impl Enthalpy {
    fn new(m: &impl Thermal) -> Self {
        Self::integrate(|t| m.rho(t) * m.cp(t))
    }

    fn integrate(rc: impl Fn(f64) -> f64) -> Self {
        let n = (H_HI - H_LO) as usize + 1;
        let i20 = (20.0 - H_LO) as usize;
        let mut table = vec![0.0; n];
        for i in i20 + 1..n {
            table[i] = table[i - 1] + rc(H_LO + i as f64 - 0.5);
        }
        for i in (0..i20).rev() {
            table[i] = table[i + 1] - rc(H_LO + i as f64 + 0.5);
        }
        Enthalpy {
            table,
            slope_lo: rc(H_LO),
            slope_hi: rc(H_HI),
        }
    }

    /// Enthalpy at `t` [°C] [J/m³ or J/kg].
    fn h(&self, t: f64) -> f64 {
        let x = t - H_LO;
        let last = self.table.len() - 1;
        if x <= 0.0 {
            self.table[0] + self.slope_lo * x
        } else if x >= last as f64 {
            self.table[last] + self.slope_hi * (x - last as f64)
        } else {
            let i = x.floor() as usize;
            self.table[i] + (self.table[i + 1] - self.table[i]) * (x - i as f64)
        }
    }
}

/// Capacity law selected once for the whole run.
enum Capacity {
    Apparent,
    Secant(Enthalpy),
    Reheat {
        /// First-heating volumetric enthalpy [J/m³].
        wet: Enthalpy,
        /// Specific enthalpy after moisture is spent [J/kg].
        dry: Enthalpy,
    },
}

/// Energy increment [J/m³] from `old` to `trial` [°C]. Only the part above
/// the last converged maximum `t_max` [°C] can consume fresh moisture. Below it, use the
/// density `rho_max` [kg/m³] at that maximum for the entire dry interval.
fn cycle_increment(
    wet: &Enthalpy,
    dry: &Enthalpy,
    rho_max: f64,
    old: f64,
    trial: f64,
    t_max: f64,
) -> f64 {
    if trial < t_max {
        rho_max * (dry.h(trial) - dry.h(old))
    } else {
        rho_max * (dry.h(t_max) - dry.h(old)) + (wet.h(trial) - wet.h(t_max))
    }
}

/// Secant capacity [J/(m³·K)] from the energy increment `delta_h` [J/m³]
/// and temperatures [°C]. Use the apparent ρ·cp for |ΔT| ≤ 1e-6 °C.
fn secant_capacity(delta_h: f64, t_new: f64, t_old: f64, fallback: f64) -> f64 {
    if (t_new - t_old).abs() > 1e-6 {
        delta_h / (t_new - t_old)
    } else {
        fallback
    }
}

/// Transient conduction with convection and radiation faces; returns the
/// nodal temperatures [°C] after `steps` backward-Euler steps of size `dt` [s]
/// and the maximum temperature reached at each node.
///
/// `material`: temperature-dependent properties. Conductivity is evaluated per
/// element at its mean nodal temperature, the capacity per node as the
/// enthalpy secant between the previous step and the Picard iterate, which
/// conserves energy across the moisture peak. Parametric fires use nodal
/// maxima for conductivity, density and moisture history
/// (see `docs/thermal-solver.md`).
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
/// Returns [`SolveError::NotConverged`] if the Picard iteration (needed when
/// some face has emissivity > 0 or the material is not constant) exceeds
/// [`PICARD_MAX_ITER`] solves in a step, and [`SolveError::NotPositiveDefinite`] if the
/// system matrix cannot be factorized (round-off on extremely small meshes).
/// Invalid input panics.
pub fn solve(
    mesh: &Mesh,
    material: &impl Thermal,
    t_initial: f64,
    bcs: &[(usize, Boundary)],
    dt: f64,
    steps: usize,
    on_step: impl FnMut(usize, &[f64]),
) -> Result<Solution, SolveError> {
    let ctl = Controls {
        dt,
        steps,
        tol: PICARD_TOL,
        max_iter: PICARD_MAX_ITER,
        force_picard: false,
    };
    solve_with(mesh, material, t_initial, bcs, ctl, on_step).map(|(s, _)| s)
}

/// [`solve`] with explicit controls; also returns the largest number of linear
/// solves needed by any step (1 on the linear path).
fn solve_with(
    mesh: &Mesh,
    material: &impl Thermal,
    t_initial: f64,
    bcs: &[(usize, Boundary)],
    ctl: Controls,
    mut on_step: impl FnMut(usize, &[f64]),
) -> Result<(Solution, usize), SolveError> {
    let Controls { dt, steps, .. } = ctl;
    assert!(
        dt.is_finite() && dt > 0.0,
        "dt must be finite and positive, got {dt}"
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
            if edge.edge != face {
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
            if edge.edge != face {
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
    let constant = material.is_constant();
    let nonlinear = ctl.force_picard || !constant || lumps.iter().any(|l| l.emissivity > 0.0);
    let capacity = if constant {
        Capacity::Apparent
    } else if lumps.iter().any(|l| matches!(l.gas, Gas::Parametric(_))) {
        Capacity::Reheat {
            wet: Enthalpy::new(material),
            dry: Enthalpy::integrate(|t| material.cp_spent(t)),
        }
    } else {
        Capacity::Secant(Enthalpy::new(material))
    };

    // Geometry: unit-conductivity element matrices and lumped areas A/3 per node.
    let ke_unit: Vec<[[f64; 3]; 3]> = mesh
        .triangles
        .iter()
        .map(|tri| element_conductivity(tri.map(|i| mesh.nodes[i]), 1.0))
        .collect();
    let mut node_area = vec![0.0; n];
    for (e, tri) in mesh.triangles.iter().enumerate() {
        for &i in tri {
            node_area[i] += mesh.signed_area(e) / 3.0;
        }
    }

    // Sparsity pattern of A = C/dt + K + H with fixed rows and columns removed
    // (diagonal only on fixed nodes). Values are rewritten at every iteration.
    let mut pattern = Vec::with_capacity(9 * mesh.triangles.len() + n);
    for tri in &mesh.triangles {
        for &r in tri {
            for &col in tri {
                if fixed_t[r].is_none() && fixed_t[col].is_none() {
                    pattern.push(Triplet::new(r, col, 1.0));
                }
            }
        }
    }
    for i in 0..n {
        pattern.push(Triplet::new(i, i, 1.0));
    }
    // Duplicate entries are summed by faer.
    let mut a = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &pattern)
        .expect("valid sparse matrix");
    let pos_of = |a: &SparseColMat<usize, f64>, r: usize, col: usize| -> usize {
        let sym = a.symbolic();
        let range = sym.col_ptr()[col]..sym.col_ptr()[col + 1];
        range.start
            + sym.row_idx()[range]
                .iter()
                .position(|&x| x == r)
                .expect("entry in pattern")
    };
    // Per element entry: (element, local i, local j, position in the value array)
    // for free-free pairs, and (element, i, j, fixed temperature) for the
    // free-fixed pairs that move to the right-hand side.
    let mut mat_entries: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut g_entries: Vec<(usize, usize, usize, f64)> = Vec::new();
    for (e, tri) in mesh.triangles.iter().enumerate() {
        for i in 0..3 {
            for j in 0..3 {
                match (fixed_t[tri[i]], fixed_t[tri[j]]) {
                    (None, None) => mat_entries.push((e, i, j, pos_of(&a, tri[i], tri[j]))),
                    (None, Some(td)) => g_entries.push((e, i, j, td)),
                    _ => {}
                }
            }
        }
    }
    let diag_pos: Vec<usize> = (0..n).map(|i| pos_of(&a, i, i)).collect();
    // The sparsity pattern never changes, so the symbolic analysis is done once.
    let symbolic = SymbolicLlt::try_new(a.symbolic(), Side::Lower)
        .expect("system matrix must be symmetric positive definite");
    let factor = |a: &SparseColMat<usize, f64>| {
        Llt::try_new_with_symbolic(symbolic.clone(), a.as_ref(), Side::Lower)
            .map_err(|_| SolveError::NotPositiveDefinite)
    };

    // `t` is the previous converged step Tⁿ; `iterate` is the Picard iterate T^(k).
    let mut t: Vec<f64> = (0..n).map(|i| fixed_t[i].unwrap_or(t_initial)).collect();
    let mut t_max = t.clone();
    let mut iterate = t.clone();
    let mut x = vec![0.0; n];
    let mut radiative = vec![0.0; n];
    let mut cap = vec![0.0; n];
    let mut g = vec![0.0; n];
    // Rewrites the matrix values, the capacity `cap` and `g` for the iterate `it`.
    // The capacity of node i is c_eff·A/3 with c_eff the enthalpy secant between
    // the previous step `tn` and `it` (apparent ρ·cp for a constant material).
    let assemble = |a: &mut SparseColMat<usize, f64>,
                    it: &[f64],
                    tn: &[f64],
                    t_max: &[f64],
                    radiative: &[f64],
                    cap: &mut [f64],
                    g: &mut [f64]| {
        for i in 0..n {
            let c_eff = match &capacity {
                Capacity::Reheat { wet, dry } => {
                    let cp = if it[i] < t_max[i] {
                        material.cp_spent(it[i])
                    } else {
                        material.cp(it[i])
                    };
                    secant_capacity(
                        cycle_increment(wet, dry, material.rho(t_max[i]), tn[i], it[i], t_max[i]),
                        it[i],
                        tn[i],
                        material.rho(it[i].max(t_max[i])) * cp,
                    )
                }
                Capacity::Apparent => material.rho(it[i]) * material.cp(it[i]),
                Capacity::Secant(h) => secant_capacity(
                    h.h(it[i]) - h.h(tn[i]),
                    it[i],
                    tn[i],
                    material.rho(it[i]) * material.cp(it[i]),
                ),
            };
            cap[i] = c_eff * node_area[i];
        }
        // Trial maxima are local to this assembly. A Picard overshoot must
        // never change the history passed to the next iteration.
        let temperature = |i: usize| {
            if matches!(capacity, Capacity::Reheat { .. }) {
                it[i].max(t_max[i])
            } else {
                it[i]
            }
        };
        let k_el: Vec<f64> = mesh
            .triangles
            .iter()
            .map(|tri| {
                let k = material
                    .k((temperature(tri[0]) + temperature(tri[1]) + temperature(tri[2])) / 3.0);
                assert!(k > 0.0, "k must be positive, got {k}");
                k
            })
            .collect();
        let val = a.val_mut();
        val.fill(0.0);
        for &(e, i, j, pos) in &mat_entries {
            val[pos] += k_el[e] * ke_unit[e][i][j];
        }
        g.fill(0.0);
        for &(e, i, j, td) in &g_entries {
            g[mesh.triangles[e][i]] += k_el[e] * ke_unit[e][i][j] * td;
        }
        for i in 0..n {
            val[diag_pos[i]] += if fixed_t[i].is_some() {
                1.0
            } else {
                assert!(cap[i] > 0.0, "rho*cp must be positive, got {}", cap[i]);
                cap[i] / dt + h_diag[i] + radiative[i]
            };
        }
    };
    if !nonlinear {
        // Constant everything: one assembly and one factorization for all steps.
        assemble(&mut a, &t, &t, &t_max, &radiative, &mut cap, &mut g);
    }
    let mut llt = factor(&a)?;
    let mut max_iterations = 0;
    for step in 0..steps {
        // Gas at the end of the step (backward Euler).
        let time = (step + 1) as f64 * dt;
        let t_gas: Vec<f64> = lumps.iter().map(|l| l.gas.temperature(time)).collect();
        iterate.copy_from_slice(&t);
        let mut iterations = 0;
        loop {
            iterations += 1;
            radiative.fill(0.0);
            for (l, &tg) in lumps.iter().zip(&t_gas) {
                if l.emissivity > 0.0 {
                    radiative[l.node] += radiative_h(l.emissivity, tg, iterate[l.node]) * l.w;
                }
            }
            if nonlinear {
                assemble(&mut a, &iterate, &t, &t_max, &radiative, &mut cap, &mut g);
                llt = factor(&a)?;
            }
            // c_eff/dt·Tⁿ − g from the previous converged step Tⁿ, plus the film terms.
            for i in 0..n {
                x[i] = match fixed_t[i] {
                    Some(td) => td,
                    None => cap[i] / dt * t[i] - g[i],
                };
            }
            for (l, &tg) in lumps.iter().zip(&t_gas) {
                let h_r = if l.emissivity > 0.0 {
                    radiative_h(l.emissivity, tg, iterate[l.node])
                } else {
                    0.0
                };
                x[l.node] += (l.h + h_r) * l.w * tg;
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
        for (m, &v) in t_max.iter_mut().zip(&t) {
            *m = m.max(v);
        }
        on_step(step + 1, &t);
    }
    Ok((Solution { t, t_max }, max_iterations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::face;
    use crate::standards::ec2_2004::Ec2Concrete;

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

    /// [`solve`] keeping only the final field.
    fn solve_t(
        mesh: &Mesh,
        material: &impl Thermal,
        t_initial: f64,
        bcs: &[(usize, Boundary)],
        dt: f64,
        steps: usize,
        on_step: impl FnMut(usize, &[f64]),
    ) -> Result<Vec<f64>, SolveError> {
        solve(mesh, material, t_initial, bcs, dt, steps, on_step).map(|s| s.t)
    }

    fn dense(n: usize, triplets: &[(usize, usize, f64)]) -> Vec<Vec<f64>> {
        let mut m = vec![vec![0.0; n]; n];
        for &(r, c, v) in triplets {
            m[r][c] += v;
        }
        m
    }

    #[test]
    fn matrix_lost_to_round_off_does_not_panic() {
        // Film and capacity terms vanish next to K, which is singular on its own. Whether
        // that ends in Ok, NotConverged or NotPositiveDefinite depends on round-off, so no
        // variant is asserted. `Section::new` rejects such sizes.
        let bc = Boundary::Convection {
            h: 25.0,
            emissivity: 0.7,
            gas: Gas::Iso834,
        };
        let concrete = Ec2Concrete {
            moisture: 1.5,
            rho_20: 2300.0,
        };
        for side in [1e-17, 1e-20, 1e-24, 1e-30] {
            let mesh = Mesh::rectangle(side, side, 4, 4);
            let _ = solve_t(
                &mesh,
                &concrete,
                20.0,
                &[(face::BOTTOM, bc)],
                30.0,
                2,
                |_, _| {},
            );
        }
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
        let t = solve_t(&m, &CONCRETE, 20.0, &[], 60.0, 10, |_, _| {}).unwrap();
        assert!(t.iter().all(|v| (v - 20.0).abs() < 1e-9));
    }

    #[test]
    fn uniform_all_fixed_same_stays_uniform() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let all = [
            (face::LEFT, Boundary::Fixed(20.0)),
            (face::RIGHT, Boundary::Fixed(20.0)),
            (face::TOP, Boundary::Fixed(20.0)),
            (face::BOTTOM, Boundary::Fixed(20.0)),
        ];
        let t = solve_t(&m, &CONCRETE, 20.0, &all, 60.0, 10, |_, _| {}).unwrap();
        assert!(t.iter().all(|v| (v - 20.0).abs() < 1e-9));
    }

    #[test]
    fn fixed_nodes_hold_value() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let t = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, Boundary::Fixed(1000.0))],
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
            (face::LEFT, Boundary::Fixed(1000.0)),
            (face::RIGHT, Boundary::Fixed(20.0)),
        ];
        let t = solve_t(&m, &CONCRETE, 20.0, &fixed, 3600.0 / 60.0, 60, |_, _| {}).unwrap();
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
        solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[
                (face::LEFT, Boundary::Fixed(1000.0)),
                (face::BOTTOM, Boundary::Fixed(20.0)),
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
        solve_t(&m, &CONCRETE, 20.0, &[], 0.0, 1, |_, _| {}).unwrap();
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
        let t = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, left)],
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
            (face::LEFT, b),
            (face::RIGHT, b),
            (face::TOP, b),
            (face::BOTTOM, b),
        ];
        let t = solve_t(&m, &CONCRETE, 300.0, &all, 60.0, 20, |_, _| {}).unwrap();
        assert!(t.iter().all(|v| (v - 300.0).abs() < 1e-9));
    }

    #[test]
    fn convection_heats_toward_gas() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let t = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot(25.0))],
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
            (face::LEFT, Boundary::Fixed(500.0)),
            (face::BOTTOM, hot(25.0)),
        ];
        let t = solve_t(&m, &CONCRETE, 20.0, &bcs, 60.0, 10, |_, _| {}).unwrap();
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
            solve_t(
                &m,
                &CONCRETE,
                20.0,
                &[(face::LEFT, left)],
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
            (face::LEFT, b),
            (face::RIGHT, b),
            (face::TOP, b),
            (face::BOTTOM, b),
        ];
        let asym = |n: usize| {
            let m = Mesh::rectangle(0.3, 0.3, n, n);
            let t = solve_t(&m, &CONCRETE, 20.0, &all, 30.0, 120, |_, _| {}).unwrap();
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
        solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot(0.0))],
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
        solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot(f64::NAN))],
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
        let bcs = [(face::LEFT, hot(25.0)), (face::LEFT, Boundary::Fixed(20.0))];
        solve_t(&m, &CONCRETE, 20.0, &bcs, 60.0, 1, |_, _| {}).unwrap();
    }

    #[test]
    fn observer_called_once_per_step() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let mut calls = Vec::new();
        solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot(25.0))],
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
        let t = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot(25.0))],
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

    fn all_faces(b: Boundary) -> [(usize, Boundary); 4] {
        [
            (face::LEFT, b),
            (face::RIGHT, b),
            (face::TOP, b),
            (face::BOTTOM, b),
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
        let t = solve_t(&m, &CONCRETE, 300.0, &all_faces(b), 60.0, 20, |_, _| {}).unwrap();
        assert!(t.iter().all(|v| (v - 300.0).abs() < 1e-9));
    }

    #[test]
    fn radiation_flux_direction() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let hot_gas = rad(25.0, 0.7, Gas::Constant(1000.0));
        let t = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, hot_gas)],
            60.0,
            30,
            |_, _| {},
        )
        .unwrap();
        assert!(t.iter().all(|&v| v >= 20.0 - 1e-9));
        assert!(t[0] > 20.0);
        let cold_gas = rad(25.0, 0.7, Gas::Constant(20.0));
        let t = solve_t(
            &m,
            &CONCRETE,
            500.0,
            &[(face::LEFT, cold_gas)],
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
            (face::LEFT, rad(25.0, 0.7, Gas::Constant(1000.0))),
            (face::RIGHT, Boundary::Fixed(20.0)),
        ];
        let t = solve_t(&m, &CONCRETE, 20.0, &bcs, 1e9, 3, |_, _| {}).unwrap();
        let err = (t[0] - 910.857).abs();
        assert!(err < 1e-3, "T_left = {}, error {err}", t[0]);
    }

    #[test]
    fn radiation_heats_faster_than_convection_alone() {
        let m = Mesh::rectangle(0.3, 0.01, 30, 1);
        let run = |emissivity: f64| {
            let bcs = [(face::LEFT, rad(25.0, emissivity, Gas::Iso834))];
            solve_t(&m, &CONCRETE, 20.0, &bcs, 30.0, 60, |_, _| {}).unwrap()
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
        let bcs = [(face::LEFT, hot(25.0))];
        let linear = solve_t(&m, &CONCRETE, 20.0, &bcs, 60.0, 60, |_, _| {}).unwrap();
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
            .zip(&picard.t)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(max_diff < 1e-6, "max diff {max_diff}");
        assert_eq!(iters, 2, "second solve confirms convergence");
    }

    #[test]
    fn non_convergence_returns_err() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let bcs = [(face::LEFT, rad(25.0, 0.7, Gas::Constant(1000.0)))];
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
        let _ = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, rad(25.0, -0.1, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "emissivity must be in [0, 1]")]
    fn emissivity_above_one_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, rad(25.0, 1.1, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "emissivity must be in [0, 1]")]
    fn nan_emissivity_panics() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve_t(
            &m,
            &CONCRETE,
            20.0,
            &[(face::LEFT, rad(25.0, f64::NAN, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    #[test]
    #[should_panic(expected = "above absolute zero")]
    fn below_absolute_zero_panics_with_radiation() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let _ = solve_t(
            &m,
            &CONCRETE,
            -300.0,
            &[(face::LEFT, rad(25.0, 0.7, Gas::Iso834))],
            60.0,
            1,
            |_, _| {},
        );
    }

    // ---- EC2 properties (PYRO-7) ----

    fn ec2(moisture: f64) -> Ec2Concrete {
        Ec2Concrete {
            moisture,
            rho_20: 2300.0,
        }
    }

    #[test]
    fn secant_capacity_conserves_enthalpy() {
        let c = ec2(3.0);
        let h = Enthalpy::new(&c);
        let fallback = c.rho(90.0) * c.cp(90.0);
        let c_eff = secant_capacity(h.h(130.0) - h.h(90.0), 130.0, 90.0, fallback);
        let jump = h.h(130.0) - h.h(90.0);
        assert!((c_eff * 40.0 - jump).abs() < 1e-9 * jump.abs());
        // The peak (2020 J/(kg·K) over 15 °C) is inside: far above the apparent value.
        assert!(c_eff > 1.5 * fallback, "{c_eff} vs {fallback}");
        // Close temperatures fall back to the apparent capacity.
        assert_eq!(secant_capacity(-1.0, 50.0, 50.0 + 1e-8, 7.0), 7.0);
        // Constant material: H = ρcp·(T − 20), exact.
        let hc = Enthalpy::new(&CONCRETE);
        let rc = CONCRETE.rho * CONCRETE.cp;
        for t in [-300.0, -50.5, 20.0, 90.3, 130.0, 1199.9, 1500.0] {
            let want = rc * (t - 20.0);
            assert!((hc.h(t) - want).abs() < 1e-9 * want.abs().max(1.0), "T={t}");
        }
    }

    #[test]
    fn enthalpy_table_captures_moisture_peak() {
        // Independent of the table: ρ = ρ20 = 2300 on 20-115 °C, cp = 900 on [20, 100]
        // and 1470 (u = 1.5 %) on (100, 115], so the integrals are exact products.
        let h = Enthalpy::new(&ec2(1.5));
        let dry = 2300.0 * 900.0 * 80.0;
        let peak = 2300.0 * 1470.0 * 15.0;
        assert!((h.h(100.0) - h.h(20.0) - dry).abs() < 1e-6 * dry);
        assert!((h.h(115.0) - h.h(100.0) - peak).abs() < 1e-6 * peak);
    }

    /// Strip, ISO 834 with h = 25 and ε = 0.7 on the left face; temperature after
    /// 30 min at node `node` (5 mm per node) for EC2 concrete with moisture `u`
    /// and step `dt` [s].
    fn t_at_node(node: usize, u: f64, dt: f64) -> f64 {
        let m = Mesh::rectangle(0.3, 0.01, 60, 1);
        let steps = (1800.0 / dt).round() as usize;
        let t = solve_t(
            &m,
            &ec2(u),
            20.0,
            &[(face::LEFT, rad(25.0, 0.7, Gas::Iso834))],
            dt,
            steps,
            |_, _| {},
        )
        .unwrap();
        t[node]
    }

    #[test]
    fn dt_sensitivity_across_moisture_peak() {
        // u = 3 %, dt = 60/30/15 s, T after 30 min [°C]:
        //   20 mm (node 4): 331.4184 / 331.3052 / 331.2208; differences 0.1132 and
        //     0.0844 (ratio 1.34: the peak layer is thin, not yet asymptotic); |60 - 15| = 0.1976.
        //   40 mm (node 8): 141.1897 / 140.3738 / 139.9335; differences 0.8159 and
        //     0.4403 (ratio 1.85, close to the 2 of a first-order scheme); |60 - 15| = 1.2562.
        // Bounds: ratio > 1.6 at 40 mm, |60 - 15| about 1.25x measured.
        let run = |node| {
            (
                t_at_node(node, 3.0, 60.0),
                t_at_node(node, 3.0, 30.0),
                t_at_node(node, 3.0, 15.0),
            )
        };
        let (a, b, c) = run(8);
        let ratio = (a - b).abs() / (b - c).abs();
        assert!(ratio > 1.6, "ratio {ratio}");
        assert!(
            (a - c).abs() < 1.57,
            "40 mm: dt 60 vs 15 diff {}",
            (a - c).abs()
        );
        let (a, b, c) = run(4);
        assert!((a - b).abs() > (b - c).abs(), "differences must shrink");
        assert!(
            (a - c).abs() < 0.25,
            "20 mm: dt 60 vs 15 diff {}",
            (a - c).abs()
        );
    }

    #[test]
    fn wetter_concrete_heats_slower() {
        // Measured T at 20 mm after 30 min: 356.42 °C (u = 0), 331.31 °C (u = 3 %).
        let (dry, wet) = (t_at_node(4, 0.0, 30.0), t_at_node(4, 3.0, 30.0));
        assert!(wet < dry - 20.0, "{wet} vs {dry}");
    }

    #[test]
    fn t_max_never_decreases() {
        let m = Mesh::rectangle(W, H, NX, NY);
        let all = all_faces(rad(25.0, 0.7, Gas::Constant(20.0)));
        let s = solve(&m, &CONCRETE, 500.0, &all, 60.0, 20, |_, _| {}).unwrap();
        assert!(s.t_max.iter().all(|&v| v == 500.0));
        assert!(s.t.iter().zip(&s.t_max).all(|(t, tm)| t <= tm));
        assert!(s.t.iter().any(|&t| t < 499.0));
        let s = solve(
            &m,
            &ec2(1.5),
            20.0,
            &[(face::LEFT, rad(25.0, 0.7, Gas::Iso834))],
            60.0,
            20,
            |_, _| {},
        )
        .unwrap();
        assert!(
            s.t.iter()
                .zip(&s.t_max)
                .all(|(t, tm)| (t - tm).abs() < 1e-9)
        );
    }

    #[test]
    fn app_case_picard_iterations() {
        // 120 min ISO 834 on the app mesh (300x500 mm, 10 mm cells, dt 30 s), three
        // exposed faces and the top at 20 °C, all with ε = 0.7, EC2 concrete u = 1.5 %.
        // Prints wall time. Measured max Picard iterations per step: 8
        // (it was 5 with constant properties); wall time 0.71 s (dev profile); the assert guards the margin
        // against PICARD_MAX_ITER (50).
        let m = Mesh::rectangle(0.3, 0.5, 30, 50);
        let fire = rad(25.0, 0.7, Gas::Iso834);
        let amb = rad(4.0, 0.7, Gas::Constant(20.0));
        let bcs = [
            (face::BOTTOM, fire),
            (face::LEFT, fire),
            (face::RIGHT, fire),
            (face::TOP, amb),
        ];
        let start = std::time::Instant::now();
        let (_, iters) = solve_with(
            &m,
            &ec2(1.5),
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
        assert!(iters <= 10, "max Picard iterations {iters}");
    }

    #[test]
    fn tee_energy_balance() {
        // Discrete energy balance on a T section (flange 480x160, web 160, h 480 mm, ISO 834
        // on web and underside, adiabatic flange ends, ambient top), EC2 concrete u = 1.5 %,
        // cell 40 mm, dt 30 s, 60 min. Q_in sums, per step and per boundary edge node, the
        // lumped film flux (h + h_r(T^n))·L/2·(Tg(t_n) − T^n) with end-of-step temperatures;
        // dH = Σ M_i·(H(T_i^N) − H(T_i^0)) with the solver's own enthalpy table and lumped
        // areas. They differ only through the Picard tolerance (h_r is evaluated at the
        // last iterate, not at T^n). Energies per metre of depth [J/m].
        // Measured: Q_in = 8.72510e7 J/m, dH = 8.72507e7 J/m, rel = 3.30e-6 (ticket bound 1e-3;
        // test bound ≈1.25× measured).
        use crate::section::{DEFAULT_CONCRETE, DT, Section, T_INITIAL};
        let section = Section::tee(0.48, 0.16, 0.16, 0.48).unwrap();
        let mesh = section.mesh(0.04);
        let bcs = section.boundaries();
        let steps = 120;
        let mut fields: Vec<Vec<f64>> = Vec::new();
        solve(
            &mesh,
            &DEFAULT_CONCRETE,
            T_INITIAL,
            &bcs,
            DT,
            steps,
            |_, t| fields.push(t.to_vec()),
        )
        .unwrap();
        let mut q_in = 0.0;
        for (n, t) in fields.iter().enumerate() {
            let time = (n + 1) as f64 * DT;
            for edge in &mesh.boundary {
                for &(face, bc) in &bcs {
                    let Boundary::Convection { h, emissivity, gas } = bc else {
                        continue;
                    };
                    if edge.edge != face {
                        continue;
                    }
                    let [p, q] = edge.nodes.map(|i| mesh.nodes[i]);
                    let w = (q[0] - p[0]).hypot(q[1] - p[1]) / 2.0;
                    let tg = gas.temperature(time);
                    for node in edge.nodes {
                        let h_r = radiative_h(emissivity, tg, t[node]);
                        q_in += DT * (h + h_r) * w * (tg - t[node]);
                    }
                }
            }
        }
        let enthalpy = Enthalpy::new(&DEFAULT_CONCRETE);
        let mut area = vec![0.0; mesh.nodes.len()];
        for (e, tri) in mesh.triangles.iter().enumerate() {
            for &i in tri {
                area[i] += mesh.signed_area(e) / 3.0;
            }
        }
        let last = fields.last().unwrap();
        let d_h: f64 = (0..mesh.nodes.len())
            .map(|i| area[i] * (enthalpy.h(last[i]) - enthalpy.h(T_INITIAL)))
            .sum();
        let rel = (q_in - d_h).abs() / d_h.abs();
        eprintln!("tee energy: q_in = {q_in}, dH = {d_h}, rel = {rel:e}");
        assert!(rel < 4.2e-6, "rel imbalance {rel}");
    }

    #[test]
    fn reheating_spends_only_the_remaining_moisture() {
        let wet = Enthalpy::new(&ec2(1.5));
        let dry = Enthalpy::integrate(|t| ec2(0.0).cp(t));
        let delta = |a, b| cycle_increment(&wet, &dry, ec2(1.5).rho(130.0), a, b, 130.0);
        let cooling = delta(130., 80.);
        assert!((cooling - ec2(1.5).rho(130.) * (dry.h(80.) - dry.h(130.))).abs() < 1e-6);
        assert!((cooling + delta(80., 130.)).abs() < 1e-6);
        assert!((cooling + delta(80., 220.) - (wet.h(220.) - wet.h(130.))).abs() < 1e-6);
    }

    #[test]
    fn cooling_keeps_conductivity_and_density_at_the_initial_peak() {
        use crate::fire::{GrowthRate, Parametric};
        // Start hotter than the gas. With constant specific heat, the entire
        // cooling run must match a material frozen at the initial k and ρ.
        struct VariableConcrete;
        impl Thermal for VariableConcrete {
            fn k(&self, t: f64) -> f64 {
                ec2(0.0).k(t)
            }
            fn cp(&self, _: f64) -> f64 {
                900.0
            }
            fn rho(&self, t: f64) -> f64 {
                ec2(0.0).rho(t)
            }
        }
        let mesh = Mesh::rectangle(0.06, 0.02, 6, 2);
        let gas = Gas::Parametric(Parametric::new(0.04, 1160., 200., GrowthRate::Medium).unwrap());
        let bcs = all_faces(rad(35.0, 0.7, gas));
        let frozen = Material {
            k: VariableConcrete.k(1000.0),
            rho: VariableConcrete.rho(1000.0),
            ..CONCRETE
        };
        let expected = solve(&mesh, &frozen, 1000., &bcs, 30., 6, |_, _| {}).unwrap();
        let actual = solve(&mesh, &VariableConcrete, 1000., &bcs, 30., 6, |_, _| {}).unwrap();
        // Maximum difference 5.68e-13 °C (round-off).
        for (a, b) in actual.t.iter().zip(expected.t) {
            assert!((a - b).abs() < 7.2e-13);
        }
    }

    // One exposed edge, remaining edges insulated. Sample every 30 s
    // including the delayed interior peak and the return below 100 °C.
    fn cycle(gas: Gas, subdivisions: usize) -> Vec<f64> {
        let mesh = Mesh::rectangle(0.06, 0.02, 6, 2);
        let dt = 30.0 / subdivisions as f64;
        let mut history = Vec::new();
        let mut t_max = vec![20.0_f64; mesh.nodes.len()];
        let mut heat = 0.0;
        let mut outward = false;
        let result = solve(
            &mesh,
            &ec2(1.5),
            20.,
            &[(face::LEFT, rad(35., 0.7, gas))],
            dt,
            360 * subdivisions,
            |step, t| {
                if step.is_multiple_of(subdivisions) {
                    history.extend_from_slice(t);
                }
                for (m, &v) in t_max.iter_mut().zip(t) {
                    *m = m.max(v);
                }
                let tg = gas.temperature(step as f64 * dt);
                for edge in mesh.boundary.iter().filter(|e| e.edge == face::LEFT) {
                    for i in edge.nodes {
                        let flux = 35.0 * (tg - t[i])
                            + 0.7
                                * STEFAN_BOLTZMANN
                                * ((tg + KELVIN).powi(4) - (t[i] + KELVIN).powi(4));
                        outward |= flux < 0.;
                        // Half of each 10 mm edge belongs to each endpoint.
                        heat += dt * 0.005 * flux;
                    }
                }
            },
        )
        .unwrap();
        assert_eq!(t_max, result.t_max);
        assert!(outward && t_max[0] > 200. && result.t[0] < 100.);
        let wet = Enthalpy::new(&ec2(1.5));
        let dry = Enthalpy::integrate(|t| ec2(0.0).cp(t));
        // Independent end-state balance: subtract heat released at fixed
        // peak density from first-heating enthalpy, weighted by nodal area.
        let mut energy = 0.;
        for (e, tri) in mesh.triangles.iter().enumerate() {
            for &i in tri {
                energy += mesh.signed_area(e) / 3.
                    * (wet.h(t_max[i])
                        - ec2(1.5).rho(t_max[i]) * (dry.h(t_max[i]) - dry.h(result.t[i])));
            }
        }
        let error = (heat - energy).abs() / energy.abs();
        eprintln!(
            "dt={dt} error={error:e} last={} peak={}",
            result.t[0], t_max[0]
        );
        // Final-state balance only. Picard tolerance accounts for the largest
        // imbalance (1.6651e-5, dropping to 6.56e-12 at a tolerance of 1e-8 °C).
        assert!(error < 2.09e-5, "relative energy imbalance {error}");
        history
    }

    #[test]
    fn parametric_cycle_energy_and_time_refinement() {
        use crate::fire::{GrowthRate::Medium, Parametric};
        // SX042a peaks at 21.3047 min, between two 30 s samples.
        let sx = Gas::Parametric(Parametric::new(0.1024, 1234., 181.8, Medium).unwrap());
        let top = sx.temperature(1278.3);
        assert!(top > sx.temperature(1260.) && top > sx.temperature(1290.));
        // Second fire: Γ = 33.64, decay = 250 Γ / 60 ≈ 140 °C/min.
        let fast = Gas::Parametric(Parametric::new(0.10, 500., 200., Medium).unwrap());
        for (gas, bound) in [(sx, 6.66), (fast, 11.22)] {
            let [a, b, c] = [1, 2, 4].map(|n| cycle(gas, n));
            let diff = |x: &[f64], y: &[f64]| {
                x.iter()
                    .zip(y)
                    .map(|(i, j)| (i - j).abs())
                    .fold(0., f64::max)
            };
            // Max differences over all nodes and common times: 9.98 → 5.32 °C
            // (SX042a), 10.09 → 8.97 °C (fast cooling).
            let coarse = diff(&a, &b);
            let fine = diff(&b, &c);
            // First-order backward Euler at fixed mesh: mean absolute
            // differences shrink by factors 2.021 and 2.113.
            let mean = |x: &[f64], y: &[f64]| {
                x.iter().zip(y).map(|(i, j)| (i - j).abs()).sum::<f64>() / x.len() as f64
            };
            let ratio = mean(&a, &b) / mean(&b, &c);
            eprintln!("coarse={coarse} fine={fine} ratio={ratio}");
            assert!(fine < coarse && fine < bound, "{coarse} → {fine}");
            assert!((ratio - 2.0).abs() < 0.15, "refinement ratio {ratio}");
        }
    }
}
