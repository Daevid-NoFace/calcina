//! Geometric clipping and integration over a reduced section.

use crate::contour::edge_crossing;
use crate::mesh::Mesh;
use crate::section::Section;

type Point = [f64; 2];
type Polygon = Vec<Point>;

fn twice_area(p: Point, q: Point, r: Point) -> f64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

fn has_area(polygon: &[Point]) -> bool {
    polygon.split_first().is_some_and(|(&p, rest)| {
        rest.windows(2)
            .any(|pair| twice_area(p, pair[0], pair[1]) > 0.0)
    })
}

/// Area and first moments about the coordinate origin.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct AreaMoments {
    /// Area [m²].
    pub area: f64,
    /// Integrals of x and y over the area, respectively [m³].
    pub first_moment: [f64; 2],
}

impl AreaMoments {
    /// Centroid coordinates [m], or `None` if there is no area.
    pub fn centroid(&self) -> Option<[f64; 2]> {
        (self.area > 0.0).then(|| self.first_moment.map(|m| m / self.area))
    }

    fn add_polygon(&mut self, polygon: &[Point], y_origin: f64) {
        let Some((&p, rest)) = polygon.split_first() else {
            return;
        };
        // A fan of triangles is exact for each convex fragment. Take cross
        // products relative to its first vertex to avoid cancellation.
        for pair in rest.windows(2) {
            let (q, r) = (pair[0], pair[1]);
            let area = 0.5 * twice_area(p, q, r);
            self.area += area;
            self.first_moment[0] += area * ((p[0] + q[0] + r[0]) / 3.0);
            self.first_moment[1] +=
                area * (((p[1] - y_origin) + (q[1] - y_origin) + (r[1] - y_origin)) / 3.0);
        }
    }
}

/// Concrete retained after clipping a section mesh.
///
/// Convex fragments keep the input mesh coordinates [m]. Interiors are
/// disjoint, and all fragments contribute even when the remaining concrete
/// has disconnected regions.
#[derive(Debug)]
pub struct ReducedSection {
    polygons: Vec<Polygon>,
}

impl ReducedSection {
    /// Retains the portion of each T3 with temperature below `level` [°C].
    ///
    /// `temperature` supplies one finite value [°C] per mesh node. The same
    /// linear edge interpolation and hot-at-equality rule as the contour
    /// extractor apply. A triangle uniformly at the level contributes no area.
    pub fn from_isotherm(mesh: &Mesh, temperature: &[f64], level: f64) -> Self {
        assert_eq!(
            temperature.len(),
            mesh.nodes.len(),
            "temperature must have one value per node"
        );
        assert!(level.is_finite(), "isotherm level must be finite");
        assert!(
            temperature.iter().all(|t| t.is_finite()),
            "temperature must be finite"
        );

        let polygons = mesh
            .triangles
            .iter()
            .filter_map(|&tri| {
                let points = tri.map(|i| mesh.nodes[i]);
                let values = tri.map(|i| temperature[i]);
                let mut retained = Vec::with_capacity(4);
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    let inside = values[i] < level;
                    if inside {
                        retained.push(points[i]);
                    }
                    if inside != (values[j] < level) {
                        retained.push(edge_crossing(
                            points[i], points[j], values[i], values[j], level,
                        ));
                    }
                }
                has_area(&retained).then_some(retained)
            })
            .collect();
        Self { polygons }
    }

    /// Removes inward rectangular bands of widths `setbacks` [m] from the section mesh.
    ///
    /// The caller supplies one finite, nonnegative width per normalized
    /// [`Section::edges`] entry. Use zero for edges without a setback. Each
    /// band stops at the endpoints of its edge, and overlapped area is removed
    /// only once. The mesh must belong to `section`.
    pub fn from_setbacks(mesh: &Mesh, section: &Section, setbacks: &[f64]) -> Self {
        let edges = section.edges();
        assert_eq!(
            setbacks.len(),
            edges.len(),
            "setbacks must have one width per section edge"
        );
        assert!(
            setbacks.iter().all(|w| w.is_finite() && *w >= 0.0),
            "setback widths must be finite and nonnegative"
        );

        let mut polygons: Vec<_> = mesh
            .triangles
            .iter()
            .map(|tri| tri.map(|i| mesh.nodes[i]).to_vec())
            .collect();
        let pairs = edges.iter().zip(edges.iter().cycle().skip(1));
        for ((a, b), &width) in pairs.zip(setbacks) {
            if width > 0.0 {
                let band = Band::inward(a.start, b.start, width);
                let mut remaining = Vec::with_capacity(polygons.len());
                for polygon in polygons {
                    band.subtract(polygon, &mut remaining);
                }
                polygons = remaining;
            }
        }
        Self { polygons }
    }

    /// Integrates the entire reduced concrete area and its first moments [m², m³].
    pub fn area_moments(&self) -> AreaMoments {
        let mut total = AreaMoments::default();
        for polygon in &self.polygons {
            total.add_polygon(polygon, 0.0);
        }
        total
    }

    /// Vertical extrema [min, max] [m] of retained concrete.
    pub(super) fn y_bounds(&self) -> Option<[f64; 2]> {
        let mut points = self.polygons.iter().flatten();
        let first = points.next()?[1];
        Some(points.fold([first, first], |[min, max], p| {
            [min.min(p[1]), max.max(p[1])]
        }))
    }

    /// Integrates a compression block relative to the extreme compression fibre.
    pub(super) fn compression_moments(
        &self,
        face_y: f64,
        depth: f64,
        from_top: bool,
        scratch: &mut Polygon,
    ) -> AreaMoments {
        let cut = AxisCut {
            axis: 1,
            limit: if from_top {
                face_y - depth
            } else {
                face_y + depth
            },
            above: from_top,
        };
        let mut total = AreaMoments::default();
        for polygon in &self.polygons {
            if polygon.iter().all(|&point| cut.contains(point)) {
                total.add_polygon(polygon, face_y);
            } else if polygon.iter().any(|&point| cut.contains(point)) {
                cut.clip(polygon, scratch);
                total.add_polygon(scratch, face_y);
            }
        }
        total
    }
}

#[derive(Clone, Copy)]
struct AxisCut {
    axis: usize,
    limit: f64,
    above: bool,
}

impl AxisCut {
    fn contains(self, point: Point) -> bool {
        if self.above {
            point[self.axis] >= self.limit
        } else {
            point[self.axis] <= self.limit
        }
    }

    fn clip(self, polygon: &[Point], output: &mut Polygon) {
        output.clear();
        for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let inside = self.contains(p);
            if inside {
                output.push(p);
            }
            if inside != self.contains(q)
                && p[self.axis] != self.limit
                && q[self.axis] != self.limit
            {
                let mut point = edge_crossing(p, q, p[self.axis], q[self.axis], self.limit);
                point[self.axis] = self.limit;
                output.push(point);
            }
        }
    }
}

struct Band([AxisCut; 4]);

impl Band {
    fn inward(a: Point, b: Point, width: f64) -> Self {
        // A normalized section runs counter-clockwise, so its interior lies to the left.
        let mut min = [a[0].min(b[0]), a[1].min(b[1])];
        let mut max = [a[0].max(b[0]), a[1].max(b[1])];
        if a[1] == b[1] {
            if a[0] < b[0] {
                max[1] += width;
            } else {
                min[1] -= width;
            }
        } else if a[1] < b[1] {
            min[0] -= width;
        } else {
            max[0] += width;
        }
        Self([
            AxisCut {
                axis: 0,
                limit: min[0],
                above: true,
            },
            AxisCut {
                axis: 0,
                limit: max[0],
                above: false,
            },
            AxisCut {
                axis: 1,
                limit: min[1],
                above: true,
            },
            AxisCut {
                axis: 1,
                limit: max[1],
                above: false,
            },
        ])
    }

    fn subtract(&self, mut polygon: Polygon, remaining: &mut Vec<Polygon>) {
        // If a side separates the polygon from the band, preserve the original.
        if self.0.iter().any(|cut| {
            polygon.iter().all(|&p| {
                let outside = AxisCut {
                    above: !cut.above,
                    ..*cut
                };
                outside.contains(p)
            })
        }) {
            remaining.push(polygon);
            return;
        }
        // Peel off the outside portion on each side. The inside portion alone
        // continues to the next side, so the four output pieces never overlap.
        let mut inside = Vec::new();
        for cut in self.0 {
            if polygon.iter().all(|&p| cut.contains(p)) {
                continue;
            }
            let mut outside = Vec::new();
            AxisCut {
                above: !cut.above,
                ..cut
            }
            .clip(&polygon, &mut outside);
            if has_area(&outside) {
                remaining.push(outside);
            }
            cut.clip(&polygon, &mut inside);
            if inside.len() < 3 {
                break;
            }
            std::mem::swap(&mut polygon, &mut inside);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_moments(reduced: &ReducedSection, area: f64, x: f64, y: f64) {
        let moments = reduced.area_moments();
        assert!((moments.area - area).abs() < 1e-12, "{moments:?}");
        assert!(
            (moments.first_moment[0] - area * x).abs() < 1e-12,
            "{moments:?}"
        );
        assert!(
            (moments.first_moment[1] - area * y).abs() < 1e-12,
            "{moments:?}"
        );
    }

    #[test]
    fn clips_t3_at_a_linear_isotherm() {
        let mesh = Mesh::rectangle(0.3, 0.5, 3, 2);
        // Analytic field reaches 500 °C at y = 0.4 m, inside the upper cells.
        let temperature: Vec<_> = mesh.nodes.iter().map(|p| 20.0 + 1200.0 * p[1]).collect();
        let reduced = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        assert_moments(&reduced, 0.12, 0.15, 0.2);
    }

    #[test]
    fn subtracts_overlapping_bands_once() {
        let section = Section::rect(0.3, 0.5).unwrap();
        let mesh = section.mesh(0.064);
        let reduced = ReducedSection::from_setbacks(&mesh, &section, &[0.1, 0.05, 0.0, 0.0]);
        // Remaining rectangle: [0, 0.25] × [0.1, 0.5].
        assert_moments(&reduced, 0.1, 0.125, 0.3);
    }

    #[test]
    fn flange_band_stops_at_web() {
        let section = Section::tee(0.6, 0.2, 0.2, 0.6).unwrap();
        let mesh = section.mesh(0.069);
        let reduced = ReducedSection::from_setbacks(
            &mesh,
            &section,
            &[0.0, 0.0, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0],
        );
        // Full T: 0.2×0.4 web and 0.6×0.2 flange. Remove a 0.2×0.05 band
        // only on the right, with centroid (0.5, 0.425).
        assert_moments(
            &reduced,
            0.19,
            (0.20 * 0.3 - 0.01 * 0.5) / 0.19,
            (0.08 * 0.2 + 0.12 * 0.5 - 0.01 * 0.425) / 0.19,
        );
    }

    #[test]
    fn full_setback_leaves_no_concrete() {
        let section = Section::rect(0.3, 0.5).unwrap();
        let mesh = section.mesh(0.061);
        let reduced = ReducedSection::from_setbacks(&mesh, &section, &[0.5, 0.0, 0.0, 0.0]);
        assert!(reduced.area_moments().centroid().is_none());
        assert!(reduced.y_bounds().is_none());
    }
}
