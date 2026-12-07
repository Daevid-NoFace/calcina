//! Structured triangular (T3) mesh of a rectangle.
//!
//! The origin is the bottom-left corner (0, 0), x points right and y points up.
//! All lengths are in SI units [m].

/// Edge indices of [`Mesh::rectangle`], counter-clockwise from the origin.
pub mod face {
    /// Edge at y = 0
    pub const BOTTOM: usize = 0;
    /// Edge at x = width
    pub const RIGHT: usize = 1;
    /// Edge at y = height
    pub const TOP: usize = 2;
    /// Edge at x = 0
    pub const LEFT: usize = 3;
}

/// One boundary edge of the mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundaryEdge {
    /// Index of the section edge this mesh edge lies on
    pub edge: usize,
    /// Node indices, ordered counter-clockwise around the domain (outward normal on the right)
    pub nodes: [usize; 2],
}

/// Triangular mesh with linear (T3) elements.
#[derive(PartialEq)]
pub struct Mesh {
    /// Node coordinates [m], as [x, y]
    pub nodes: Vec<[f64; 2]>,
    /// Element connectivity: node indices, counter-clockwise
    pub triangles: Vec<[usize; 3]>,
    /// Boundary edges, tagged by face
    pub boundary: Vec<BoundaryEdge>,
}

impl Mesh {
    /// Structured mesh of a `width` × `height` [m] rectangle.
    ///
    /// `nx` and `ny` count **cells**, not nodes: the mesh has (nx+1)(ny+1) nodes
    /// and 2·nx·ny triangles. Each cell is split along the diagonal from its
    /// bottom-left to its top-right corner.
    ///
    /// Node (i, j) has id `j*(nx+1) + i` and coordinates (i·width/nx, j·height/ny).
    // Note: a single diagonal direction means two cell corners belong to 2
    // triangles and the other two to 1, so lumped mass is not exactly symmetric.
    // Alternate the diagonal per cell if that ever matters.
    pub fn rectangle(width: f64, height: f64, nx: usize, ny: usize) -> Mesh {
        assert!(
            width.is_finite() && width > 0.0,
            "width must be finite and positive, got {width}"
        );
        assert!(
            height.is_finite() && height > 0.0,
            "height must be finite and positive, got {height}"
        );
        assert!(nx >= 1, "nx must be at least 1, got {nx}");
        assert!(ny >= 1, "ny must be at least 1, got {ny}");

        let id = |i: usize, j: usize| j * (nx + 1) + i;

        let mut nodes = Vec::with_capacity((nx + 1) * (ny + 1));
        for j in 0..=ny {
            for i in 0..=nx {
                nodes.push([i as f64 * width / nx as f64, j as f64 * height / ny as f64]);
            }
        }

        let mut triangles = Vec::with_capacity(2 * nx * ny);
        for j in 0..ny {
            for i in 0..nx {
                let n0 = id(i, j);
                let n1 = id(i + 1, j);
                let n2 = id(i, j + 1);
                let n3 = id(i + 1, j + 1);
                triangles.push([n0, n1, n3]);
                triangles.push([n0, n3, n2]);
            }
        }

        let mut boundary = Vec::with_capacity(2 * (nx + ny));
        for i in 0..nx {
            boundary.push(BoundaryEdge {
                edge: face::BOTTOM,
                nodes: [id(i, 0), id(i + 1, 0)],
            });
        }
        for j in 0..ny {
            boundary.push(BoundaryEdge {
                edge: face::RIGHT,
                nodes: [id(nx, j), id(nx, j + 1)],
            });
        }
        for i in (0..nx).rev() {
            boundary.push(BoundaryEdge {
                edge: face::TOP,
                nodes: [id(i + 1, ny), id(i, ny)],
            });
        }
        for j in (0..ny).rev() {
            boundary.push(BoundaryEdge {
                edge: face::LEFT,
                nodes: [id(0, j + 1), id(0, j)],
            });
        }

        Mesh {
            nodes,
            triangles,
            boundary,
        }
    }

    /// Signed area of triangle `e` [m²]; positive when its nodes are counter-clockwise.
    pub fn signed_area(&self, e: usize) -> f64 {
        let [a, b, c] = self.triangles[e];
        let [x0, y0] = self.nodes[a];
        let [x1, y1] = self.nodes[b];
        let [x2, y2] = self.nodes[c];
        0.5 * ((x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 0.3;
    const H: f64 = 0.5;
    const NX: usize = 3;
    const NY: usize = 5;
    const EPS: f64 = 1e-12;

    fn mesh() -> Mesh {
        Mesh::rectangle(W, H, NX, NY)
    }

    fn edges(m: &Mesh, face: usize) -> Vec<&BoundaryEdge> {
        m.boundary.iter().filter(|e| e.edge == face).collect()
    }

    #[test]
    fn counts() {
        let m = mesh();
        assert_eq!(m.nodes.len(), (NX + 1) * (NY + 1));
        assert_eq!(m.triangles.len(), 2 * NX * NY);
        assert_eq!(m.boundary.len(), 2 * (NX + NY));
    }

    #[test]
    fn triangles_are_ccw_with_uniform_area() {
        let m = mesh();
        let expected = W * H / (2.0 * (NX * NY) as f64);
        for e in 0..m.triangles.len() {
            let a = m.signed_area(e);
            assert!(a > 0.0, "triangle {e} not counter-clockwise: {a}");
            assert!((a - expected).abs() < EPS, "triangle {e} area {a}");
        }
    }

    #[test]
    fn areas_sum_to_rectangle() {
        let m = mesh();
        let total: f64 = (0..m.triangles.len()).map(|e| m.signed_area(e)).sum();
        assert!((total - W * H).abs() < EPS);
    }

    #[test]
    fn boundary_faces() {
        let m = mesh();
        let cases = [
            (face::BOTTOM, NX, W),
            (face::TOP, NX, W),
            (face::RIGHT, NY, H),
            (face::LEFT, NY, H),
        ];
        for (face, count, side) in cases {
            let es = edges(&m, face);
            assert_eq!(es.len(), count, "{face:?} count");
            let mut len = 0.0;
            for e in &es {
                let [x0, y0] = m.nodes[e.nodes[0]];
                let [x1, y1] = m.nodes[e.nodes[1]];
                len += ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                for p in [[x0, y0], [x1, y1]] {
                    match face {
                        face::BOTTOM => assert!(p[1].abs() < EPS),
                        face::TOP => assert!((p[1] - H).abs() < EPS),
                        face::LEFT => assert!(p[0].abs() < EPS),
                        face::RIGHT => assert!((p[0] - W).abs() < EPS),
                        _ => unreachable!(),
                    }
                }
                // orientation: counter-clockwise around the domain
                match face {
                    face::BOTTOM => assert!(x1 > x0),
                    face::RIGHT => assert!(y1 > y0),
                    face::TOP => assert!(x1 < x0),
                    face::LEFT => assert!(y1 < y0),
                    _ => unreachable!(),
                }
            }
            assert!((len - side).abs() < EPS, "{face:?} length {len}");
        }
    }

    #[test]
    fn corner_nodes() {
        let m = mesh();
        let first = m.nodes[0];
        let last = m.nodes[m.nodes.len() - 1];
        assert!(first[0].abs() < EPS && first[1].abs() < EPS);
        assert!((last[0] - W).abs() < EPS && (last[1] - H).abs() < EPS);
    }

    #[test]
    fn node_coordinates() {
        let m = mesh();
        for j in 0..=NY {
            for i in 0..=NX {
                let [x, y] = m.nodes[j * (NX + 1) + i];
                let ex = i as f64 * W / NX as f64;
                let ey = j as f64 * H / NY as f64;
                assert!((x - ex).abs() < EPS, "node ({i},{j}) x {x} != {ex}");
                assert!((y - ey).abs() < EPS, "node ({i},{j}) y {y} != {ey}");
            }
        }
    }

    #[test]
    fn cells_split_along_rising_diagonal() {
        let m = mesh();
        for j in 0..NY {
            for i in 0..NX {
                let n0 = j * (NX + 1) + i;
                let n1 = n0 + 1;
                let n2 = n0 + NX + 1;
                let n3 = n2 + 1;
                let k = 2 * (j * NX + i);
                assert_eq!(m.triangles[k], [n0, n1, n3], "cell ({i},{j}) lower");
                assert_eq!(m.triangles[k + 1], [n0, n3, n2], "cell ({i},{j}) upper");
            }
        }
    }

    #[test]
    #[should_panic(expected = "width must be finite and positive")]
    fn zero_width_panics() {
        Mesh::rectangle(0.0, H, NX, NY);
    }

    #[test]
    #[should_panic(expected = "height must be finite and positive")]
    fn negative_height_panics() {
        Mesh::rectangle(W, -1.0, NX, NY);
    }

    #[test]
    #[should_panic(expected = "width must be finite and positive")]
    fn infinite_width_panics() {
        Mesh::rectangle(f64::INFINITY, H, NX, NY);
    }

    #[test]
    #[should_panic(expected = "height must be finite and positive")]
    fn nan_height_panics() {
        Mesh::rectangle(W, f64::NAN, NX, NY);
    }

    #[test]
    #[should_panic(expected = "nx must be at least 1")]
    fn zero_nx_panics() {
        Mesh::rectangle(W, H, 0, NY);
    }

    #[test]
    #[should_panic(expected = "ny must be at least 1")]
    fn zero_ny_panics() {
        Mesh::rectangle(W, H, NX, 0);
    }
}
