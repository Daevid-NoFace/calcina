//! 2D transient conduction on T3 (linear triangle) meshes.
//!
//! Plane problem: all quantities are per metre of depth out of plane.
//! SI units, temperatures in °C.

use crate::material::Material;
use crate::mesh::Mesh;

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
}
