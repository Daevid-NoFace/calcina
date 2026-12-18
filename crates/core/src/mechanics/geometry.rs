//! Geometric clipping and integration over a reduced section.

use std::collections::BTreeMap;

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
        Self::clip_temperature(mesh, temperature, level, false, 1.0)
    }

    /// Retains concrete through the isotherm, with horizontal coordinates scaled
    /// from the thermal strip to mechanical section coordinates when needed.
    pub(super) fn through_isotherm(
        mesh: &Mesh,
        temperature: &[f64],
        level: f64,
        x_scale: f64,
    ) -> Self {
        Self::clip_temperature(mesh, temperature, level, true, x_scale)
    }

    fn clip_temperature(
        mesh: &Mesh,
        temperature: &[f64],
        level: f64,
        include_level: bool,
        x_scale: f64,
    ) -> Self {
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

        let is_retained = |value| value < level || (include_level && value == level);
        let polygons = mesh
            .triangles
            .iter()
            .filter_map(|&tri| {
                let points = tri.map(|i| [x_scale * mesh.nodes[i][0], mesh.nodes[i][1]]);
                let values = tri.map(|i| temperature[i]);
                let mut retained = Vec::with_capacity(4);
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    let inside = is_retained(values[i]);
                    if inside {
                        retained.push(points[i]);
                    }
                    if inside != is_retained(values[j]) {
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

    /// Width profile of the union of disjoint fragments on both sides of each ordinate.
    pub(super) fn width_profile(&self) -> WidthProfile {
        WidthProfile::from_polygons(&self.polygons)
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

    /// Scales x from thermal strip coordinates to mechanical section coordinates.
    pub(super) fn scale_width(&mut self, scale: f64) {
        for point in self.polygons.iter_mut().flatten() {
            point[0] *= scale;
        }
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
        let mut total = AreaMoments::default();
        self.visit_compression(face_y, depth, from_top, scratch, |polygon| {
            total.add_polygon(polygon, face_y);
        });
        total
    }

    /// Closed boundaries in mechanical coordinates [m], only built for a trace.
    pub(super) fn contours(&self) -> Vec<Polygon> {
        let mut boundary = Boundary::default();
        for polygon in &self.polygons {
            boundary.add(polygon);
        }
        boundary.rings()
    }

    /// Use exactly the clipping plane and fragments integrated by the solver.
    pub(super) fn compression_contours(
        &self,
        face_y: f64,
        depth: f64,
        from_top: bool,
    ) -> Vec<Polygon> {
        let mut boundary = Boundary::default();
        self.visit_compression(face_y, depth, from_top, &mut Vec::new(), |polygon| {
            if has_area(polygon) {
                boundary.add(polygon);
            }
        });
        boundary.rings()
    }

    fn visit_compression(
        &self,
        face_y: f64,
        depth: f64,
        from_top: bool,
        scratch: &mut Polygon,
        mut visit: impl FnMut(&[Point]),
    ) {
        let cut = AxisCut {
            axis: 1,
            limit: if from_top {
                face_y - depth
            } else {
                face_y + depth
            },
            above: from_top,
        };
        for polygon in &self.polygons {
            if polygon.iter().all(|&point| cut.contains(point)) {
                visit(polygon);
            } else if polygon.iter().any(|&point| cut.contains(point)) {
                cut.clip(polygon, scratch);
                visit(scratch);
            }
        }
    }
}

// Adjacent T3s can interpolate the same crossing in opposite directions.
// Match vertices at 1 pm resolution, retaining the original f64 coordinates.
type Vertex = [i64; 2];

fn vertex(point: Point) -> Vertex {
    point.map(|x| (x * 1e12).round() as i64)
}

/// Directed edges of the union. Opposite fragment edges cancel. Keeping the
/// winding of each fragment also preserves holes and disconnected components.
#[derive(Default)]
struct Boundary {
    edges: BTreeMap<Vertex, Vec<(Vertex, Point)>>,
}

impl Boundary {
    fn add(&mut self, polygon: &[Point]) {
        for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let (a, b) = (vertex(p), vertex(q));
            if a == b {
                continue;
            }
            if let Some(reverse) = self.edges.get_mut(&b)
                && let Some(i) = reverse.iter().position(|&(end, _)| end == a)
            {
                reverse.swap_remove(i);
                if reverse.is_empty() {
                    self.edges.remove(&b);
                }
            } else {
                self.edges.entry(a).or_default().push((b, p));
            }
        }
    }

    fn rings(mut self) -> Vec<Polygon> {
        let mut rings = Vec::new();
        while let Some(&start) = self.edges.keys().next() {
            let mut ring = Vec::new();
            let mut current = start;
            loop {
                // Inserting closed polygons and removing opposite pairs keeps
                // the in-degree equal to the out-degree at every vertex.
                let edges = self.edges.get_mut(&current).expect("balanced boundary");
                let (next, point) = edges.pop().expect("nonempty edge list");
                if edges.is_empty() {
                    self.edges.remove(&current);
                }
                ring.push(point);
                current = next;
                if current == start {
                    break;
                }
            }
            if ring.len() >= 3 {
                rings.push(ring);
            }
        }
        rings
    }
}

/// Piecewise-linear section width along normalized height, including jumps at
/// horizontal edges. Widths are summed because fragment interiors do not overlap.
#[derive(Default)]
pub(super) struct WidthProfile {
    height: f64,
    points: Vec<WidthPoint>,
}

struct WidthPoint {
    y: f64,
    below: f64,
    above: f64,
}

struct WidthChange {
    y: f64,
    width: f64,
    slope: f64,
}

impl WidthProfile {
    fn from_polygons(polygons: &[Polygon]) -> Self {
        let [bottom, top] = polygons
            .iter()
            .flatten()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
                [lo.min(p[1]), hi.max(p[1])]
            });
        let height = top - bottom;
        if height <= 0.0 {
            return Self::default();
        }

        // Merge almost identical ordinates caused by clipping a shared edge in
        // opposite directions. This also avoids slopes over round-off-sized spans.
        let normalized = |y: f64| (((y - bottom) / height) * 1e10).round() / 1e10;
        let mut changes = Vec::new();
        for p in polygons {
            for pair in p[1..].windows(2) {
                let mut tri = [p[0], pair[0], pair[1]].map(|[x, y]| [x, normalized(y)]);
                tri.sort_by(|a, b| a[1].total_cmp(&b[1]));
                let [[x0, y0], [x1, y1], [x2, y2]] = tri;
                if y0 == y2 {
                    continue;
                }
                let width = (x1 - (x0 + (y1 - y0) / (y2 - y0) * (x2 - x0))).abs();
                for (start, end, w0, w1) in [(y0, y1, 0.0, width), (y1, y2, width, 0.0)] {
                    if start < end {
                        let slope = (w1 - w0) / (end - start);
                        changes.push(WidthChange {
                            y: start,
                            width: w0,
                            slope,
                        });
                        changes.push(WidthChange {
                            y: end,
                            width: -w1,
                            slope: -slope,
                        });
                    }
                }
            }
        }
        changes.sort_by(|a, b| a.y.total_cmp(&b.y));

        let mut profile = Self {
            height,
            points: Vec::new(),
        };
        let mut width = 0.0;
        let mut slope = 0.0;
        let mut prev = 0.0;
        for event in changes.chunk_by(|a, b| a.y == b.y) {
            let y = event[0].y;
            width += slope * (y - prev);
            let below = width;
            for change in event {
                width += change.width;
                slope += change.slope;
            }
            profile.points.push(WidthPoint {
                y,
                below,
                above: width,
            });
            prev = y;
        }
        profile
    }

    /// Minimum width [m] between depths [m] from the compression face.
    /// Only the inside limit counts at a boundary coinciding with a flange.
    pub(super) fn minimum_width(&self, start: f64, end: f64, from_top: bool) -> f64 {
        if self.height <= 0.0 || start >= end {
            return 0.0;
        }
        let [lo, hi] = if from_top {
            [1.0 - end / self.height, 1.0 - start / self.height]
        } else {
            [start / self.height, end / self.height]
        };
        // Match the ordinate precision used when assembling the profile.
        let [lo, hi] = [lo, hi].map(|v| (v * 1e10).round() / 1e10);
        let mut minimum = f64::INFINITY;
        for pair in self.points.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let (left, right) = (a.y.max(lo), b.y.min(hi));
            if left < right {
                let y = if a.above < b.below { left } else { right };
                let t = (y - a.y) / (b.y - a.y);
                minimum = minimum.min((1.0 - t) * a.above + t * b.below);
            }
        }
        if minimum.is_finite() {
            minimum.max(0.0)
        } else {
            0.0
        }
    }

    /// One-sided width at the extreme compression fibre and maximum width
    /// between the fibre and the neutral axis, respectively [m].
    pub(super) fn compression_widths(&self, depth: f64, from_top: bool) -> (f64, f64) {
        let (Some(first), Some(last)) = (self.points.first(), self.points.last()) else {
            return (0.0, 0.0);
        };
        let fraction = (depth / self.height).clamp(0.0, 1.0);
        let edge = if from_top { last.below } else { first.above }.max(0.0);
        let cutoff = if from_top { 1.0 - fraction } else { fraction };
        let k = self.points.partition_point(|p| p.y < cutoff);
        let at = match (
            k.checked_sub(1).map(|i| &self.points[i]),
            self.points.get(k),
        ) {
            (_, Some(p)) if p.y == cutoff => {
                if from_top {
                    p.above
                } else {
                    p.below
                }
            }
            (Some(a), Some(b)) => {
                let t = (cutoff - a.y) / (b.y - a.y);
                a.above + t * (b.below - a.above)
            }
            _ => edge,
        };
        let interior = if from_top {
            let start = self.points.partition_point(|p| p.y <= cutoff);
            &self.points[start..]
        } else {
            &self.points[..k]
        };
        let max = interior
            .iter()
            .fold(edge.max(at), |max, p| max.max(p.below).max(p.above));
        (edge, max)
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

    fn ring_area(ring: &[Point]) -> f64 {
        ring.iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(&p, &q)| twice_area([0.0, 0.0], p, q) / 2.0)
            .sum()
    }

    #[test]
    fn contours_preserve_holes_and_disconnected_compression_blocks() {
        let mesh = Mesh::rectangle(1.0, 1.0, 4, 4);
        let field: Vec<_> = mesh
            .nodes
            .iter()
            .map(|&[x, y]| if x == 0.5 && y == 0.5 { 800.0 } else { 200.0 })
            .collect();
        let reduced = ReducedSection::from_isotherm(&mesh, &field, 500.0);
        let contours = reduced.contours();
        assert_eq!(contours.len(), 2);
        assert!(ring_area(&contours[1]) < 0.0);
        assert!(
            (ring_area(&contours[0]) + ring_area(&contours[1]) - reduced.area_moments().area).abs()
                < 1e-12
        );

        let field: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| if p[0] == 0.5 { 800.0 } else { 200.0 })
            .collect();
        let split = ReducedSection::from_isotherm(&mesh, &field, 500.0);
        for (face, top) in [(0.0, false), (1.0, true)] {
            let blocks = split.compression_contours(face, 0.33, top);
            assert_eq!(blocks.len(), 2);
            for block in blocks {
                assert!((ring_area(&block) - 0.375 * 0.33).abs() < 1e-12);
                assert!(block.iter().all(|p| (p[1] - face).abs() <= 0.33 + 1e-12));
            }
        }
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

    #[test]
    fn shear_width_includes_tips_and_only_inside_limits_at_flange_steps() {
        let profile = WidthProfile::from_polygons(&[vec![[0.0, 0.0], [0.5, 1.0], [-0.5, 1.0]]]);
        assert_eq!(profile.minimum_width(0.2, 1.0, true), 0.0);
        assert!((profile.minimum_width(0.2, 0.8, true) - 0.2).abs() < 1e-10);
        let tee = Section::tee(0.6, 0.2, 0.2, 0.3).unwrap();
        let mesh = tee.mesh(0.031);
        let profile = ReducedSection::from_isotherm(&mesh, &vec![20.0; mesh.nodes.len()], 500.0)
            .width_profile();
        assert!((profile.minimum_width(0.1, 0.3, false) - 0.6).abs() < 1e-10);
        assert!((profile.minimum_width(0.0, 0.3, true) - 0.2).abs() < 1e-10);
    }

    #[test]
    fn compression_width_profile_excludes_flange_beyond_neutral_axis() {
        let section = Section::tee(0.6, 0.2, 0.2, 0.3).unwrap();
        let mesh = section.mesh(0.031);
        let reduced = ReducedSection::from_isotherm(&mesh, &vec![20.0; mesh.nodes.len()], 500.0);
        let profile = reduced.width_profile();
        let (edge, shallow) = profile.compression_widths(0.099, false);
        let (_, deep) = profile.compression_widths(0.105, false);
        assert!((edge - 0.2).abs() < 1e-10);
        assert!((shallow - 0.2).abs() < 1e-10);
        assert!((deep - 0.6).abs() < 1e-10);
        let (top, max) = profile.compression_widths(0.25, true);
        assert!((top - 0.6).abs() < 1e-10 && (max - 0.6).abs() < 1e-10);
    }

    #[test]
    fn compression_width_profile_adds_strips_without_the_gap() {
        let mesh = Mesh::rectangle(0.5, 0.5, 19, 17);
        let temperature: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| 500.0 + 1000.0 * (p[0].min(0.5 - p[0]) - 0.113))
            .collect();
        let reduced = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        let profile = reduced.width_profile();
        for from_top in [false, true] {
            let (edge, max) = profile.compression_widths(0.273, from_top);
            assert!((edge - 0.226).abs() < 1e-10, "{edge}");
            assert!((max - 0.226).abs() < 1e-10, "{max}");
        }
    }
}
