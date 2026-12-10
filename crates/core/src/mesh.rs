//! Structured triangular (T3) meshes: a rectangle ([`Mesh::rectangle`]) and a
//! clipped-grid orthogonal polygon ([`Mesh::orthogonal`]).
//!
//! The origin is the bottom-left corner (0, 0), x points right and y points up.
//! All lengths are in SI units [m].

/// Minimum number of cells in every grid interval, so every thickness gets at least 4 cells.
pub const N_MIN: usize = 4;

/// Rounds a length ratio to the nearest integer, half up, ignoring float noise.
///
/// `(145.0 / 1000.0) / 0.01` is 14.499999999999998 although the exact ratio is 14.5;
/// the tiny relative nudge makes such near-halves round up like an exact .5 does.
pub(crate) fn round_ratio(r: f64) -> usize {
    (r * (1.0 + 1e-9)).round() as usize
}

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
#[derive(Debug, PartialEq)]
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

    /// Clipped-grid T3 mesh of a simple orthogonal polygon (CCW vertices [m], origin at bbox min).
    /// Boundary edge tag = index of the polygon edge it lies on.
    ///
    /// Grid lines pass through every vertex coordinate; each interval between two
    /// lines is split in `max(`[`N_MIN`]`, round(length / cell))` equal cells. A cell is
    /// kept when its centre is inside the polygon, and is split like [`Mesh::rectangle`].
    /// Only nodes used by a kept cell exist, numbered row by row (so a rectangle gets
    /// exactly the numbering of [`Mesh::rectangle`]).
    ///
    /// Panics if `cell` is not finite and positive, there are fewer than 4 vertices,
    /// an edge is not axis-aligned or has zero length, the outline is clockwise, or
    /// its bounding-box minimum is not the origin.
    // ponytail: no graded refinement and no node cap here; automatic cell with a node
    // cap comes with M2.8 when the builder allows new dimensions; unstructured mesher
    // for free polygons in M6.
    pub fn orthogonal(outline: &[[f64; 2]], cell: f64) -> Mesh {
        assert!(
            cell.is_finite() && cell > 0.0,
            "cell must be finite and positive, got {cell}"
        );
        let n = outline.len();
        assert!(n >= 4, "outline needs at least 4 vertices, got {n}");
        for i in 0..n {
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            assert!(p[0] == q[0] || p[1] == q[1], "edge {i} is not axis-aligned");
            assert!(p != q, "zero-length edge {i}");
        }
        let area2: f64 = (0..n)
            .map(|i| {
                let (p, q) = (outline[i], outline[(i + 1) % n]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum();
        assert!(area2 > 0.0, "outline must be counter-clockwise");
        let min = |k: usize| outline.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        assert!(
            min(0) == 0.0 && min(1) == 0.0,
            "outline must start at the origin (bbox min)"
        );

        // Grid lines per axis, and the line index of every vertex coordinate.
        let axis = |k: usize| -> (Vec<f64>, Vec<f64>, Vec<usize>) {
            let mut keys: Vec<f64> = outline.iter().map(|p| p[k]).collect();
            keys.sort_by(f64::total_cmp);
            keys.dedup();
            let mut lines = Vec::new();
            let mut at = vec![0];
            for w in keys.windows(2) {
                let (a, b) = (w[0], w[1]);
                let m = N_MIN.max(round_ratio((b - a) / cell));
                lines.extend((0..m).map(|i| a + i as f64 * (b - a) / m as f64));
                at.push(lines.len());
            }
            lines.push(*keys.last().expect("non-empty outline"));
            (keys, lines, at)
        };
        let (kx, xs, ax) = axis(0);
        let (ky, ys, ay) = axis(1);
        let (cx, cy) = (xs.len() - 1, ys.len() - 1);
        let gid = |i: usize, j: usize| j * (xs.len()) + i;

        // Crossing number of a ray towards +x over the vertical edges.
        let inside = |x: f64, y: f64| {
            (0..n)
                .filter(|&i| {
                    let (p, q) = (outline[i], outline[(i + 1) % n]);
                    p[0] == q[0] && p[0] > x && p[1].min(q[1]) < y && y < p[1].max(q[1])
                })
                .count()
                % 2
                == 1
        };

        let mut kept = Vec::new();
        let mut used = vec![false; xs.len() * ys.len()];
        for j in 0..cy {
            for i in 0..cx {
                if inside(0.5 * (xs[i] + xs[i + 1]), 0.5 * (ys[j] + ys[j + 1])) {
                    kept.push((i, j));
                    for g in [gid(i, j), gid(i + 1, j), gid(i, j + 1), gid(i + 1, j + 1)] {
                        used[g] = true;
                    }
                }
            }
        }

        let mut renum = vec![usize::MAX; used.len()];
        let mut nodes = Vec::new();
        for j in 0..ys.len() {
            for i in 0..xs.len() {
                if used[gid(i, j)] {
                    renum[gid(i, j)] = nodes.len();
                    nodes.push([xs[i], ys[j]]);
                }
            }
        }
        let id = |i: usize, j: usize| renum[gid(i, j)];

        let mut triangles = Vec::with_capacity(2 * kept.len());
        for &(i, j) in &kept {
            let (n0, n1, n2, n3) = (id(i, j), id(i + 1, j), id(i, j + 1), id(i + 1, j + 1));
            triangles.push([n0, n1, n3]);
            triangles.push([n0, n3, n2]);
        }

        let mut boundary = Vec::new();
        for k in 0..n {
            let (p, q) = (outline[k], outline[(k + 1) % n]);
            let pos = |keys: &[f64], at: &[usize], v: f64| {
                at[keys.iter().position(|&c| c == v).expect("vertex on grid")]
            };
            let (i0, j0) = (pos(&kx, &ax, p[0]), pos(&ky, &ay, p[1]));
            let (i1, j1) = (pos(&kx, &ax, q[0]), pos(&ky, &ay, q[1]));
            let steps = i0.abs_diff(i1).max(j0.abs_diff(j1));
            let step = |a: usize, b: usize, s: usize| match a.cmp(&b) {
                std::cmp::Ordering::Less => a + s,
                std::cmp::Ordering::Equal => a,
                std::cmp::Ordering::Greater => a - s,
            };
            for s in 0..steps {
                let a = id(step(i0, i1, s), step(j0, j1, s));
                let b = id(step(i0, i1, s + 1), step(j0, j1, s + 1));
                boundary.push(BoundaryEdge {
                    edge: k,
                    nodes: [a, b],
                });
            }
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

    /// Triangle containing the point (x, y) [m] and its barycentric weights λ (sum 1),
    /// or `None` outside the mesh. The `usize` indexes `self.triangles`; `λ[k]` is the
    /// weight of node `self.triangles[i][k]`.
    ///
    /// A point counts as inside when every λ >= -1e-12, so points on shared edges,
    /// nodes and the boundary are found. Returns the first triangle that contains it,
    /// so the result is deterministic.
    pub fn locate(&self, x: f64, y: f64) -> Option<(usize, [f64; 3])> {
        // ponytail: linear scan, O(triangles) per query; add a bucket grid if queries
        // get slow (e.g. M6 large meshes).
        const TOL: f64 = 1e-12;
        for (e, &[a, b, c]) in self.triangles.iter().enumerate() {
            let [x0, y0] = self.nodes[a];
            let [x1, y1] = self.nodes[b];
            let [x2, y2] = self.nodes[c];
            let det = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
            if det == 0.0 {
                continue;
            }
            let l0 = ((y1 - y2) * (x - x2) + (x2 - x1) * (y - y2)) / det;
            let l1 = ((y2 - y0) * (x - x2) + (x0 - x2) * (y - y2)) / det;
            let l2 = 1.0 - l0 - l1;
            if l0 >= -TOL && l1 >= -TOL && l2 >= -TOL {
                return Some((e, [l0, l1, l2]));
            }
        }
        None
    }

    /// Linear interpolation of the nodal field `t` at (x, y) [m]: Σ λᵢ·t[nodeᵢ] on the
    /// triangle from [`Mesh::locate`]. `None` outside the mesh. `t` is in any unit
    /// (the result has the same).
    pub fn interpolate(&self, t: &[f64], x: f64, y: f64) -> Option<f64> {
        let (e, l) = self.locate(x, y)?;
        Some(self.eval(t, e, l))
    }

    /// Value of the nodal field `t` at a point already located by [`Mesh::locate`]
    /// (triangle `e`, weights `l`): Σ λₖ·t[nodeₖ].
    pub fn eval(&self, t: &[f64], e: usize, l: [f64; 3]) -> f64 {
        let tri = self.triangles[e];
        (0..3).map(|k| l[k] * t[tri[k]]).sum()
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

    fn rect_outline(b: f64, h: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [b, 0.0], [b, h], [0.0, h]]
    }

    /// L shape, plus a mid-side vertex on the bottom edge (collinear edges).
    fn l_outline() -> Vec<[f64; 2]> {
        vec![
            [0.0, 0.0],
            [0.1, 0.0],
            [0.3, 0.0],
            [0.3, 0.1],
            [0.1, 0.1],
            [0.1, 0.4],
            [0.0, 0.4],
        ]
    }

    fn shoelace(o: &[[f64; 2]]) -> f64 {
        let n = o.len();
        (0..n)
            .map(|i| o[i][0] * o[(i + 1) % n][1] - o[(i + 1) % n][0] * o[i][1])
            .sum::<f64>()
            / 2.0
    }

    #[test]
    fn orthogonal_rectangle_equals_rectangle() {
        for (b, h, cell) in [
            (0.3, 0.6, 0.01),
            (0.15, 0.6, 0.15 / 12.0),
            (0.01, 0.2, 0.002),
            (0.305, 0.145, 0.01),
        ] {
            let nx = N_MIN.max(round_ratio(b / cell));
            let ny = N_MIN.max(round_ratio(h / cell));
            assert!(
                Mesh::orthogonal(&rect_outline(b, h), cell) == Mesh::rectangle(b, h, nx, ny),
                "{b} x {h} @ {cell}"
            );
        }
    }

    #[test]
    fn orthogonal_areas_and_conformity() {
        for o in [l_outline(), rect_outline(0.2, 0.3)] {
            let m = Mesh::orthogonal(&o, 0.02);
            let total: f64 = (0..m.triangles.len()).map(|e| m.signed_area(e)).sum();
            assert!((total - shoelace(&o)).abs() < 1e-12 * shoelace(&o));
            assert!((0..m.triangles.len()).all(|e| m.signed_area(e) > 0.0));
            let mut used = vec![false; m.nodes.len()];
            let mut count = std::collections::HashMap::new();
            for t in &m.triangles {
                for k in 0..3 {
                    used[t[k]] = true;
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            assert!(used.iter().all(|&u| u), "unused node");
            assert!(count.values().all(|&c| c == 1 || c == 2));
            let mut once: Vec<_> = count
                .iter()
                .filter(|(_, c)| **c == 1)
                .map(|(k, _)| *k)
                .collect();
            let mut bnd: Vec<_> = m
                .boundary
                .iter()
                .map(|e| (e.nodes[0].min(e.nodes[1]), e.nodes[0].max(e.nodes[1])))
                .collect();
            once.sort();
            bnd.sort();
            assert_eq!(once, bnd);
        }
    }

    #[test]
    fn orthogonal_boundary_is_tagged_per_polygon_edge() {
        let o = l_outline();
        let m = Mesh::orthogonal(&o, 0.02);
        for i in 0..o.len() {
            let (p, q) = (o[i], o[(i + 1) % o.len()]);
            let mut len = 0.0;
            for e in m.boundary.iter().filter(|e| e.edge == i) {
                let (a, b) = (m.nodes[e.nodes[0]], m.nodes[e.nodes[1]]);
                len += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                for v in [a, b] {
                    for k in 0..2 {
                        let (lo, hi) = (p[k].min(q[k]), p[k].max(q[k]));
                        assert!(v[k] >= lo - EPS && v[k] <= hi + EPS, "edge {i} off span");
                    }
                }
                // moves along the edge direction (CCW)
                let d = [b[0] - a[0], b[1] - a[1]];
                assert!(d[0] * (q[0] - p[0]) + d[1] * (q[1] - p[1]) > 0.0);
            }
            let want = (q[0] - p[0]).abs() + (q[1] - p[1]).abs();
            assert!(
                (len - want).abs() < 1e-12 * want,
                "edge {i}: {len} vs {want}"
            );
        }
    }

    #[test]
    fn orthogonal_has_at_least_n_min_cells_per_interval() {
        // Flange overhang 25 mm at cell 10 mm: 4 cells, not 3.
        let (bf, hf, h) = (0.35, 0.1, 0.5);
        let o = [
            [0.025, 0.0],
            [0.325, 0.0],
            [0.325, h - hf],
            [bf, h - hf],
            [bf, h],
            [0.0, h],
            [0.0, h - hf],
            [0.025, h - hf],
        ];
        let m = Mesh::orthogonal(&o, 0.01);
        let mut xs: Vec<f64> = m
            .nodes
            .iter()
            .map(|n| n[0])
            .filter(|&x| x <= 0.025 + EPS)
            .collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < EPS);
        assert_eq!(xs.len(), N_MIN + 1);
    }

    #[test]
    #[should_panic(expected = "counter-clockwise")]
    fn orthogonal_rejects_clockwise_outline() {
        Mesh::orthogonal(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]], 0.1);
    }

    #[test]
    #[should_panic(expected = "not axis-aligned")]
    fn orthogonal_rejects_diagonal_edges() {
        Mesh::orthogonal(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 2.0]], 0.1);
    }

    fn tee_mesh() -> Mesh {
        // bf 0.48, hf 0.16, bw 0.16, h 0.48; web x 0.16..0.32, flange y 0.32..0.48
        let o = [
            [0.16, 0.0],
            [0.32, 0.0],
            [0.32, 0.32],
            [0.48, 0.32],
            [0.48, 0.48],
            [0.0, 0.48],
            [0.0, 0.32],
            [0.16, 0.32],
        ];
        Mesh::orthogonal(&o, 0.04)
    }

    #[test]
    fn locate_nodes_and_centroids() {
        let m = tee_mesh();
        for (i, n) in m.nodes.iter().enumerate() {
            let (e, l) = m.locate(n[0], n[1]).unwrap();
            let k = m.triangles[e].iter().position(|&v| v == i).unwrap();
            assert!((l[k] - 1.0).abs() < 1e-9, "node {i}: {l:?}");
        }
        for e in [0, 7, m.triangles.len() - 1] {
            let [a, b, c] = m.triangles[e];
            let x = (m.nodes[a][0] + m.nodes[b][0] + m.nodes[c][0]) / 3.0;
            let y = (m.nodes[a][1] + m.nodes[b][1] + m.nodes[c][1]) / 3.0;
            let (f, l) = m.locate(x, y).unwrap();
            assert_eq!(f, e);
            assert!(l.iter().all(|w| (w - 1.0 / 3.0).abs() < 1e-9), "{l:?}");
            assert!((l.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn locate_outside_and_on_edges() {
        let m = tee_mesh();
        assert!(m.locate(0.05, 0.1).is_none()); // void under the flange
        assert!(m.locate(-0.01, 0.4).is_none());
        assert!(m.locate(0.2, 0.6).is_none());
        assert!(m.locate(0.5, 0.5).is_none());
        // on a shared interior edge, on the boundary, on the re-entrant corner
        assert!(m.locate(0.24, 0.2).is_some());
        assert!(m.locate(0.16, 0.2).is_some());
        assert!(m.locate(0.16, 0.32).is_some());
        assert!(m.locate(0.48, 0.4).is_some());
        // just inside the void next to the web face
        assert!(m.locate(0.159, 0.2).is_none());
        assert!(m.locate(0.16 - 1e-9, 0.2).is_none());
        // tolerance works both ways: 1e-14 m outside a boundary edge is still found
        assert!(m.locate(0.16 - 1e-14, 0.2).is_some());
        assert!(m.locate(0.2, -1e-14).is_some());
    }

    #[test]
    fn interpolate_is_exact_on_linear_field() {
        let m = tee_mesh();
        let f = |x: f64, y: f64| 3.0 + 40.0 * x - 25.0 * y;
        let t: Vec<f64> = m.nodes.iter().map(|n| f(n[0], n[1])).collect();
        for (x, y) in [(0.2, 0.1), (0.07, 0.4), (0.4, 0.33), (0.171, 0.2999)] {
            assert!((m.interpolate(&t, x, y).unwrap() - f(x, y)).abs() < 1e-9);
        }
        assert!(m.interpolate(&t, 0.05, 0.1).is_none());
    }
}
