//! Isotherm extraction (marching triangles) on a T3 mesh.

use std::collections::HashSet;

use crate::mesh::Mesh;

/// Coordinates [m] where the linearly interpolated edge field reaches `level`.
pub(crate) fn edge_crossing(p: [f64; 2], q: [f64; 2], tp: f64, tq: f64, level: f64) -> [f64; 2] {
    let s = (level - tp) / (tq - tp);
    [p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])]
}

/// Segments of the isoline `field = level` over `mesh`.
///
/// `field`: nodal values (e.g. temperatures [°C]), one per mesh node.
/// `level`: isoline value, same unit as `field`.
///
/// Tie rule: a node is hot if `T >= level`, cold otherwise. An edge is crossed
/// only when its nodes have different classes, so a triangle has 0 or 2
/// crossed edges and gives at most one segment. The crossing point is the
/// linear interpolation `p + (level - Tp)/(Tq - Tp)·(q - p)`, exact for T3.
/// Zero-length segments (endpoints equal within 1e-12) are skipped.
/// A segment lying exactly on a mesh edge (both endpoints are nodes at
/// `level`) is emitted once, not once per adjacent triangle. Endpoints
/// are coordinates [m] as `[[x0, y0], [x1, y1]]`.
pub fn isotherm(mesh: &Mesh, field: &[f64], level: f64) -> Vec<[[f64; 2]; 2]> {
    assert_eq!(
        field.len(),
        mesh.nodes.len(),
        "field must have one value per node"
    );
    assert!(level.is_finite(), "level must be finite, got {level}");
    assert!(field.iter().all(|v| v.is_finite()), "field must be finite");
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for tri in &mesh.triangles {
        let mut pts = Vec::with_capacity(2);
        let mut ids = Vec::with_capacity(2);
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (i, j) = (tri[a], tri[b]);
            if (field[i] >= level) != (field[j] >= level) {
                let (p, q) = (mesh.nodes[i], mesh.nodes[j]);
                ids.push(if field[i] == level {
                    Some(i)
                } else if field[j] == level {
                    Some(j)
                } else {
                    None
                });
                pts.push(edge_crossing(p, q, field[i], field[j], level));
            }
        }
        if let [a, b] = pts[..]
            && ((a[0] - b[0]).abs() > 1e-12 || (a[1] - b[1]).abs() > 1e-12)
        {
            if let [Some(m), Some(n)] = ids[..]
                && !seen.insert((m.min(n), m.max(n)))
            {
                continue;
            }
            out.push([a, b]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-12;

    fn len(s: &[[f64; 2]; 2]) -> f64 {
        (s[0][0] - s[1][0]).hypot(s[0][1] - s[1][1])
    }

    #[test]
    fn linear_field_gives_straight_line() {
        let m = Mesh::rectangle(0.3, 0.5, 6, 10);
        let f: Vec<f64> = m.nodes.iter().map(|p| 20.0 + 2000.0 * p[0]).collect();
        let segs = isotherm(&m, &f, 500.0);
        assert!(!segs.is_empty());
        for s in &segs {
            for p in s {
                assert!((p[0] - 0.24).abs() < EPS, "x = {}", p[0]);
            }
        }
        let total: f64 = segs.iter().map(len).sum();
        assert!((total - 0.5).abs() < EPS, "total = {total}");
    }

    #[test]
    fn level_hitting_nodes_exactly() {
        let m = Mesh::rectangle(0.3, 0.5, 6, 10);
        let f: Vec<f64> = m.nodes.iter().map(|p| 1000.0 * p[0]).collect();
        let segs = isotherm(&m, &f, 250.0);
        let total: f64 = segs.iter().map(len).sum();
        assert!((total - 0.5).abs() < EPS, "total = {total}");
        for (i, s) in segs.iter().enumerate() {
            assert!(len(s) > EPS, "zero-length segment {i}");
            for t in &segs[..i] {
                let same = |a: [f64; 2], b: [f64; 2]| {
                    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
                };
                assert!(
                    !(same(s[0], t[0]) && same(s[1], t[1]) || same(s[0], t[1]) && same(s[1], t[0])),
                    "duplicate segment {i}"
                );
            }
        }
    }

    #[test]
    fn no_crossing_gives_empty() {
        let m = Mesh::rectangle(0.3, 0.5, 6, 10);
        let f = vec![20.0; m.nodes.len()];
        assert!(isotherm(&m, &f, 500.0).is_empty());
    }

    #[test]
    fn diagonal_field() {
        let m = Mesh::rectangle(1.0, 1.0, 8, 8);
        let f: Vec<f64> = m.nodes.iter().map(|p| p[0] + p[1]).collect();
        let segs = isotherm(&m, &f, 0.9);
        assert!(!segs.is_empty());
        for s in &segs {
            for p in s {
                assert!((p[0] + p[1] - 0.9).abs() < EPS);
            }
        }
        let total: f64 = segs.iter().map(len).sum();
        let expected = 0.9 * 2f64.sqrt();
        assert!((total - expected).abs() < 1e-9, "total = {total}");
    }

    #[test]
    fn plateau_edge_not_duplicated() {
        let m = Mesh::rectangle(2.0, 1.0, 2, 1);
        let mut f = vec![0.0; m.nodes.len()];
        f[1] = 500.0;
        f[4] = 500.0;
        let segs = isotherm(&m, &f, 500.0);
        assert_eq!(segs.len(), 1);
        let total: f64 = segs.iter().map(len).sum();
        assert!((total - 1.0).abs() < EPS, "total = {total}");
    }

    #[test]
    #[should_panic(expected = "field must be finite")]
    fn nan_field_panics() {
        let m = Mesh::rectangle(1.0, 1.0, 2, 2);
        let mut f = vec![0.0; m.nodes.len()];
        f[0] = f64::NAN;
        isotherm(&m, &f, 0.5);
    }

    #[test]
    #[should_panic(expected = "one value per node")]
    fn wrong_field_length_panics() {
        let m = Mesh::rectangle(1.0, 1.0, 2, 2);
        isotherm(&m, &[0.0], 0.5);
    }
}
