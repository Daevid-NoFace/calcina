//! Orthogonal polygon section with per-edge exposure, templates (rectangle,
//! slab, T, I) and the shared constants: the one place that turns a section
//! into a mesh plus boundary conditions.
//!
//! Shared by the CLI, the WASM boundary and the validation tests, so every
//! front end uses the same model. Lengths are in metres [m], temperatures in °C.
//! Origin: bottom-left corner, x to the right, y up (see [`crate::mesh`]).

use crate::fire::Gas;
use crate::mesh::Mesh;
use crate::standards::ec2_2004::Ec2Concrete;
use crate::thermal2d::Boundary;
use serde::{Deserialize, Serialize};

/// Convection coefficient on exposed faces [W/(m²·K)], with radiation added separately.
/// EN 1992-1-2:2004 Annex A, A(2) for ISO 834. Calcina assumes the same value for E119
/// and for a constant gas temperature. See [`h_exposed`].
pub const H_EXPOSED: f64 = 25.0;
/// Convection coefficient on faces exposed to a parametric fire [W/(m²·K)]:
/// EN 1991-1-2 §3.3.1.1(3).
pub const H_PARAMETRIC: f64 = 35.0;
/// Convection coefficient on unexposed faces [W/(m²·K)]: 4 plus radiation (EN 1991-1-2 §3.1).
/// The 9 W/(m²·K) alternative lumps radiation in and is not used.
pub const H_UNEXPOSED: f64 = 4.0;
/// Surface emissivity of concrete [-], on all faces (EN 1992-1-2 Annex A, A(2)).
pub const EMISSIVITY: f64 = 0.7;
/// Ambient gas temperature on unexposed faces [°C].
pub const T_AMBIENT: f64 = 20.0;
/// Initial temperature [°C].
pub const T_INITIAL: f64 = 20.0;
/// Fixed time step [s].
pub const DT: f64 = 30.0;
/// Default concrete: EN 1992-1-2 Annex A, A(2): moisture 1.5 % by weight,
/// 2300 kg/m³ at 20 °C, lower-limit conductivity.
pub const DEFAULT_CONCRETE: Ec2Concrete = Ec2Concrete {
    moisture: 1.5,
    rho_20: 2300.0,
};

/// Smallest distance allowed between two distinct vertex coordinates on the same axis [m]
/// (0.001 mm). In 2D the element conductance does not depend on size, while the film and
/// capacity terms shrink with it and are lost to round-off: the factorization fails, the
/// field stays at its initial value or Picard stalls. Failures start near 1e-12 m.
pub const MIN_GAP: f64 = 1e-6;

/// Convection coefficient on the faces exposed to `fire` [W/(m²·K)].
pub fn h_exposed(fire: Gas) -> f64 {
    match fire {
        Gas::Parametric(_) => H_PARAMETRIC,
        Gas::Iso834 | Gas::AstmE119 | Gas::Constant(_) => H_EXPOSED,
    }
}

/// What a face is exposed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Exposure {
    /// Fire exposure with the h of [`h_exposed`] (25 or 35 W/(m²·K)) and ε = 0.7
    Fire,
    /// Ambient air at 20 °C: h = 4 W/(m²·K), ε = 0.7
    Ambient,
    /// No heat flow through the face (symmetry plane or insulated)
    Adiabatic,
}

/// Side width of the strip that stands for a slab [m].
pub const SLAB_STRIP: f64 = 0.010;

/// One edge of a section outline: where it starts and what it is exposed to.
///
/// The edge runs from `start` to the start of the next edge (the last edge
/// closes back to the first). The exposure belongs to the edge, not the vertex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Start vertex [x, y] [m]
    pub start: [f64; 2],
    /// What the edge is exposed to
    pub exposure: Exposure,
}

/// Why a [`Section`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SectionError {
    /// A coordinate is NaN or infinite
    NonFinite,
    /// Fewer than 4 edges remain after normalization
    TooFewEdges,
    /// The edge is neither horizontal nor vertical
    NotOrthogonal {
        /// Index of the edge
        edge: usize,
    },
    /// Two edges intersect, touch or overlap (`a < b`, indices after normalization)
    SelfIntersecting {
        /// Index of the first edge
        a: usize,
        /// Index of the second edge
        b: usize,
    },
    /// No edge is exposed to fire
    NoFireEdge,
    /// A template dimension is not finite and positive
    InvalidDimension {
        /// Name of the parameter
        name: &'static str,
    },
    /// The web is wider than a flange
    WebWiderThanFlange,
    /// The flanges are taller than the section
    FlangesTooTall,
    /// Two distinct vertex coordinates are closer than [`MIN_GAP`]
    DetailTooSmall,
}

impl std::fmt::Display for SectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFinite => write!(f, "a coordinate is not finite"),
            Self::TooFewEdges => write!(f, "a section needs at least 4 edges"),
            Self::NotOrthogonal { edge } => {
                write!(f, "edge {edge} is neither horizontal nor vertical")
            }
            Self::SelfIntersecting { a, b } => write!(f, "edges {a} and {b} intersect or touch"),
            Self::NoFireEdge => write!(f, "at least one edge must be exposed to fire"),
            Self::InvalidDimension { name } => {
                write!(f, "{name} must be finite and positive")
            }
            Self::WebWiderThanFlange => write!(f, "the web is wider than a flange"),
            Self::FlangesTooTall => write!(f, "the flanges are taller than the section"),
            Self::DetailTooSmall => write!(f, "the section has a detail thinner than 0.001 mm"),
        }
    }
}

impl std::error::Error for SectionError {}

/// Orthogonal simple polygon with an [`Exposure`] per edge.
///
/// The fields are private: a `Section` that exists is valid and normalized
/// (see [`Section::new`]). To change an exposure, edit a copy of
/// [`Section::edges`] and call [`Section::new`] again.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    edges: Vec<Edge>,
}

/// Axis-aligned bounding box `[min_x, max_x, min_y, max_y]` of the segment `p`-`q`.
fn seg_box(p: [f64; 2], q: [f64; 2]) -> [f64; 4] {
    [
        p[0].min(q[0]),
        p[0].max(q[0]),
        p[1].min(q[1]),
        p[1].max(q[1]),
    ]
}

/// True when edges `i` and `i + 1` (cyclic) are collinear, point the same way and share the exposure.
fn mergeable(edges: &[Edge], i: usize) -> bool {
    let n = edges.len();
    let (a, b, c) = (
        edges[i].start,
        edges[(i + 1) % n].start,
        edges[(i + 2) % n].start,
    );
    if edges[i].exposure != edges[(i + 1) % n].exposure {
        return false;
    }
    let (d1, d2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    let horizontal = d1[1] == 0.0 && d2[1] == 0.0 && d1[0] * d2[0] > 0.0;
    let vertical = d1[0] == 0.0 && d2[0] == 0.0 && d1[1] * d2[1] > 0.0;
    horizontal || vertical
}

/// `Ok(v)` when `v` is finite and positive, else `InvalidDimension { name }`.
fn dim(name: &'static str, v: f64) -> Result<f64, SectionError> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(SectionError::InvalidDimension { name })
    }
}

/// A parametric section outline, dimensions in metres.
///
/// [`Template::edges`] returns the raw outline in a fixed vertex order: edge `i` runs
/// from vertex `i` to vertex `i + 1` (the last closes to the first). This order is a
/// public contract: the `exposure` list of a project file indexes it. An I beam with
/// zero web height has 8 edges instead of 12. Zero-length edges (for example a T with
/// `bw == bf` or `hf == h`) are allowed in the raw outline and dropped by
/// [`Section::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Template {
    /// Rectangle `b` × `h` [m]; edges: bottom, right, top, left (fire, fire, ambient, fire)
    Rect {
        /// Width [m]
        b: f64,
        /// Height [m]
        h: f64,
    },
    /// Slab of depth `h` [m]: a [`SLAB_STRIP`]-wide strip (fire, adiabatic, ambient, adiabatic)
    Slab {
        /// Depth [m]
        h: f64,
    },
    /// T section: flange on top of a centred web (8 edges)
    Tee {
        /// Flange width [m]
        bf: f64,
        /// Flange height [m]
        hf: f64,
        /// Web width [m]
        bw: f64,
        /// Total height [m]
        h: f64,
    },
    /// I section: two flanges and a centred web (12 edges, 8 if the web height is zero)
    IBeam {
        /// Top flange width [m]
        bft: f64,
        /// Top flange height [m]
        hft: f64,
        /// Web width [m]
        bw: f64,
        /// Bottom flange width [m]
        bfb: f64,
        /// Bottom flange height [m]
        hfb: f64,
        /// Total height [m]
        h: f64,
    },
}

impl Template {
    /// Validates the dimensions and returns the raw outline with the default exposures
    /// (before [`Section::new`] normalization). See the type docs for the edge order.
    pub fn edges(&self) -> Result<Vec<Edge>, SectionError> {
        use Exposure::{Adiabatic, Ambient, Fire};
        let rect = |b: f64, h: f64, exp: [Exposure; 4]| -> Result<Vec<Edge>, SectionError> {
            let (b, h) = (dim("b", b)?, dim("h", h)?);
            let v = [[0.0, 0.0], [b, 0.0], [b, h], [0.0, h]];
            Ok((0..4)
                .map(|i| Edge {
                    start: v[i],
                    exposure: exp[i],
                })
                .collect())
        };
        match *self {
            Template::Rect { b, h } => rect(b, h, [Fire, Fire, Ambient, Fire]),
            Template::Slab { h } => rect(SLAB_STRIP, h, [Fire, Adiabatic, Ambient, Adiabatic]),
            Template::Tee { bf, hf, bw, h } => {
                let (bf, hf, bw, h) =
                    (dim("bf", bf)?, dim("hf", hf)?, dim("bw", bw)?, dim("h", h)?);
                if bw > bf {
                    return Err(SectionError::WebWiderThanFlange);
                }
                if hf > h {
                    return Err(SectionError::FlangesTooTall);
                }
                let (o, yu) = ((bf - bw) / 2.0, h - hf);
                let (xl, xr) = (o, o + bw);
                let pts = [
                    ([xl, 0.0], Fire),
                    ([xr, 0.0], Fire),
                    ([xr, yu], Fire),
                    ([bf, yu], Adiabatic),
                    ([bf, h], Ambient),
                    ([0.0, h], Adiabatic),
                    ([0.0, yu], Fire),
                    ([xl, yu], Fire),
                ];
                Ok(pts
                    .iter()
                    .map(|&(start, exposure)| Edge { start, exposure })
                    .collect())
            }
            Template::IBeam {
                bft,
                hft,
                bw,
                bfb,
                hfb,
                h,
            } => {
                let (bft, hft) = (dim("bft", bft)?, dim("hft", hft)?);
                let (bw, bfb) = (dim("bw", bw)?, dim("bfb", bfb)?);
                let (hfb, h) = (dim("hfb", hfb)?, dim("h", h)?);
                if bw > bft || bw > bfb {
                    return Err(SectionError::WebWiderThanFlange);
                }
                let hw = h - hft - hfb;
                if hw < -1e-9 * h {
                    return Err(SectionError::FlangesTooTall);
                }
                let xa = bft.max(bfb) / 2.0;
                let (xlb, xrb) = (xa - bfb / 2.0, xa + bfb / 2.0);
                let (xlt, xrt) = (xa - bft / 2.0, xa + bft / 2.0);
                let (xlw, xrw) = (xa - bw / 2.0, xa + bw / 2.0);
                let y1 = hfb;
                let pts = if hw <= 1e-9 * h {
                    // Zero web: the flanges are stacked, no web vertices.
                    vec![
                        ([xlb, 0.0], Fire),
                        ([xrb, 0.0], Fire),
                        ([xrb, y1], Fire),
                        ([xrt, y1], Fire),
                        ([xrt, h], Ambient),
                        ([xlt, h], Fire),
                        ([xlt, y1], Fire),
                        ([xlb, y1], Fire),
                    ]
                } else {
                    let y2 = h - hft;
                    vec![
                        ([xlb, 0.0], Fire),
                        ([xrb, 0.0], Fire),
                        ([xrb, y1], Fire),
                        ([xrw, y1], Fire),
                        ([xrw, y2], Fire),
                        ([xrt, y2], Fire),
                        ([xrt, h], Ambient),
                        ([xlt, h], Fire),
                        ([xlt, y2], Fire),
                        ([xlw, y2], Fire),
                        ([xlw, y1], Fire),
                        ([xlb, y1], Fire),
                    ]
                };
                Ok(pts
                    .iter()
                    .map(|&(start, exposure)| Edge { start, exposure })
                    .collect())
            }
        }
    }
}

impl Section {
    /// Builds a section from the outline `edges`, normalizing it in this order
    /// (which also decides which error wins):
    ///
    /// 1. [`SectionError::NonFinite`] on any NaN or infinite coordinate.
    /// 2. Zero-length edges are dropped (their exposure is lost).
    /// 3. Consecutive collinear edges with the same direction and exposure are
    ///    merged, also across the last-to-first wrap.
    /// 4. [`SectionError::TooFewEdges`] below 4 edges.
    /// 5. [`SectionError::NotOrthogonal`] if an edge is not exactly horizontal or vertical.
    /// 6. [`SectionError::DetailTooSmall`] if two distinct x (or y) coordinates are closer
    ///    than [`MIN_GAP`], the overall width and height included.
    /// 7. Counter-clockwise orientation (exposures stay on their geometric edge).
    /// 8. Translation so the bounding-box minimum is the origin.
    /// 9. Rotation so edge 0 starts at the lowest vertex (ties: lowest x).
    /// 10. [`SectionError::SelfIntersecting`] if two edges intersect, touch or overlap
    ///     (adjacent edges doubling back included).
    /// 11. [`SectionError::NoFireEdge`] if no edge is exposed to fire.
    pub fn new(mut edges: Vec<Edge>) -> Result<Section, SectionError> {
        if edges.iter().any(|e| !e.start.iter().all(|c| c.is_finite())) {
            return Err(SectionError::NonFinite);
        }
        while let Some(i) =
            (0..edges.len()).find(|&i| edges[i].start == edges[(i + 1) % edges.len()].start)
        {
            edges.remove(i);
        }
        while let Some(i) = (0..edges.len()).find(|&i| mergeable(&edges, i)) {
            let n = edges.len();
            edges.remove((i + 1) % n);
        }
        let n = edges.len();
        if n < 4 {
            return Err(SectionError::TooFewEdges);
        }
        for i in 0..n {
            let (p, q) = (edges[i].start, edges[(i + 1) % n].start);
            if p[0] != q[0] && p[1] != q[1] {
                return Err(SectionError::NotOrthogonal { edge: i });
            }
        }
        for axis in 0..2 {
            let mut c: Vec<f64> = edges.iter().map(|e| e.start[axis]).collect();
            c.sort_by(f64::total_cmp);
            if c.windows(2).any(|w| w[1] > w[0] && w[1] - w[0] < MIN_GAP) {
                return Err(SectionError::DetailTooSmall);
            }
        }
        // Shoelace relative to the first vertex: far-from-origin outlines keep the sign.
        let p0 = edges[0].start;
        let area2: f64 = (0..n)
            .map(|i| {
                let (p, q) = (edges[i].start, edges[(i + 1) % n].start);
                let (p, q) = ([p[0] - p0[0], p[1] - p0[1]], [q[0] - p0[0], q[1] - p0[1]]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum();
        if area2 < 0.0 {
            // Reversed vertex k is original vertex n-1-k; the edge between
            // reversed k and k+1 is original edge (n-2-k) mod n.
            edges = (0..n)
                .map(|k| Edge {
                    start: edges[n - 1 - k].start,
                    exposure: edges[(2 * n - 2 - k) % n].exposure,
                })
                .collect();
        }
        let min_x = edges
            .iter()
            .map(|e| e.start[0])
            .fold(f64::INFINITY, f64::min);
        let min_y = edges
            .iter()
            .map(|e| e.start[1])
            .fold(f64::INFINITY, f64::min);
        for e in &mut edges {
            e.start = [e.start[0] - min_x, e.start[1] - min_y];
        }
        let first = (0..n)
            .min_by(|&a, &b| {
                let (p, q) = (edges[a].start, edges[b].start);
                p[1].total_cmp(&q[1]).then(p[0].total_cmp(&q[0]))
            })
            .expect("n >= 4");
        edges.rotate_left(first);
        for a in 0..n {
            for b in a + 1..n {
                let (pa, qa) = (edges[a].start, edges[(a + 1) % n].start);
                let (pb, qb) = (edges[b].start, edges[(b + 1) % n].start);
                let hit = if b == a + 1 || (a == 0 && b == n - 1) {
                    // Adjacent: only doubling back (anti-parallel) is invalid.
                    let (da, db) = (
                        [qa[0] - pa[0], qa[1] - pa[1]],
                        [qb[0] - pb[0], qb[1] - pb[1]],
                    );
                    da[0] * db[0] < 0.0 || da[1] * db[1] < 0.0
                } else {
                    // Axis-aligned segments intersect iff their closed boxes do.
                    let (ba, bb) = (seg_box(pa, qa), seg_box(pb, qb));
                    ba[0] <= bb[1] && bb[0] <= ba[1] && ba[2] <= bb[3] && bb[2] <= ba[3]
                };
                if hit {
                    return Err(SectionError::SelfIntersecting { a, b });
                }
            }
        }
        if !edges.iter().any(|e| e.exposure == Exposure::Fire) {
            return Err(SectionError::NoFireEdge);
        }
        Ok(Section { edges })
    }

    /// The outline, counter-clockwise; edge `i` runs from `edges()[i].start` to the next start.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Rectangle `b` × `h` [m]; edges as in [`crate::mesh::face`] (bottom, right, top, left).
    /// Default exposure: fire on bottom, right and left, ambient on top.
    pub fn rect(b: f64, h: f64) -> Result<Section, SectionError> {
        Section::new(Template::Rect { b, h }.edges()?)
    }

    /// Slab of depth `h` [m]: a [`SLAB_STRIP`]-wide strip, fire below, ambient above,
    /// adiabatic sides (symmetry planes).
    pub fn slab(h: f64) -> Result<Section, SectionError> {
        Section::new(Template::Slab { h }.edges()?)
    }

    /// T section [m]: flange `bf` × `hf` on top of a centred web of width `bw`, total height `h`.
    ///
    /// Needs `bw <= bf` and `hf <= h` (equality allowed). With the default exposures,
    /// `bw == bf` still gives a 6-edge outline (the adiabatic flange ends beside the fire
    /// web sides are not merged); it becomes the 4-edge rectangle only once the flange
    /// ends get the web's exposure.
    /// Default exposure: fire everywhere except the flange ends (adiabatic) and the top (ambient).
    pub fn tee(bf: f64, hf: f64, bw: f64, h: f64) -> Result<Section, SectionError> {
        Section::new(Template::Tee { bf, hf, bw, h }.edges()?)
    }

    /// I section [m]: top flange `bft` × `hft`, bottom flange `bfb` × `hfb`, web of width `bw`,
    /// total height `h`, all centred on one vertical axis.
    ///
    /// Needs `bw <= bft`, `bw <= bfb` and `hft + hfb <= h`, with a relative tolerance of
    /// 1e-9 on the web height `h - hft - hfb`. A zero web height is allowed: the flanges are
    /// stacked (the top flange underside sits at `hfb`, the top stays at `h`). Default
    /// exposure: fire everywhere except the top face of the top flange (ambient).
    pub fn i_beam(
        bft: f64,
        hft: f64,
        bw: f64,
        bfb: f64,
        hfb: f64,
        h: f64,
    ) -> Result<Section, SectionError> {
        Section::new(
            Template::IBeam {
                bft,
                hft,
                bw,
                bfb,
                hfb,
                h,
            }
            .edges()?,
        )
    }

    /// Clipped-grid mesh with cells of about `cell` [m] (see [`Mesh::orthogonal`]);
    /// boundary edges are tagged with the section edge index. Panics if `cell` is not
    /// finite and positive.
    pub fn mesh(&self, cell: f64) -> Mesh {
        let outline: Vec<[f64; 2]> = self.edges.iter().map(|e| e.start).collect();
        Mesh::orthogonal(&outline, cell)
    }

    /// ISO 834 boundary conditions for [`crate::thermal2d::solve`].
    pub fn boundaries(&self) -> Vec<(usize, Boundary)> {
        self.boundaries_for(Gas::Iso834)
    }

    /// Boundary conditions in edge order. Only fire edges use `fire`.
    /// Ambient edges stay at 20 °C and adiabatic edges have no boundary term.
    pub fn boundaries_for(&self, fire: Gas) -> Vec<(usize, Boundary)> {
        self.edges
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let (h, gas) = match e.exposure {
                    Exposure::Fire => (h_exposed(fire), fire),
                    Exposure::Ambient => (H_UNEXPOSED, Gas::Constant(T_AMBIENT)),
                    Exposure::Adiabatic => return None,
                };
                Some((
                    i,
                    Boundary::Convection {
                        h,
                        emissivity: EMISSIVITY,
                        gas,
                    },
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{N_MIN, face, round_ratio};
    use Exposure::{Adiabatic, Ambient, Fire};

    /// Bounding-box size `(width, height)` [m]; the box starts at the origin.
    fn size_of(s: &Section) -> (f64, f64) {
        let max = |k: usize| s.edges.iter().map(|e| e.start[k]).fold(0.0, f64::max);
        (max(0), max(1))
    }

    /// Cells `(nx, ny)` of the rectangle mesh for a target `cell` [m] (what the removed `Section::cells` did).
    fn cells(s: &Section, cell: f64) -> (usize, usize) {
        let (b, h) = size_of(s);
        (
            N_MIN.max(round_ratio(b / cell)),
            N_MIN.max(round_ratio(h / cell)),
        )
    }
    fn e(x: f64, y: f64, exposure: Exposure) -> Edge {
        Edge {
            start: [x, y],
            exposure,
        }
    }

    /// Rectangle with the given exposures (bottom, right, top, left).
    fn rect4(b: f64, h: f64, x: [Exposure; 4]) -> Section {
        let mut ed = Section::rect(b, h).unwrap().edges().to_vec();
        for (edge, exp) in ed.iter_mut().zip(x) {
            edge.exposure = exp;
        }
        Section::new(ed).unwrap()
    }

    fn fire_bottom() -> Section {
        rect4(0.3, 0.6, [Fire, Adiabatic, Ambient, Ambient])
    }

    /// Shoelace area of a normalized section.
    fn area(s: &Section) -> f64 {
        let ed = s.edges();
        (0..ed.len())
            .map(|i| {
                let (p, q) = (ed[i].start, ed[(i + 1) % ed.len()].start);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum::<f64>()
            / 2.0
    }

    fn exposures(s: &Section) -> Vec<Exposure> {
        s.edges().iter().map(|e| e.exposure).collect()
    }

    #[test]
    fn cells_match_integer_mm_rounding() {
        for d in 100..=2000u32 {
            let m = d as f64 / 1000.0;
            let s = rect4(m, m, [Fire, Ambient, Ambient, Ambient]);
            let want = ((d as f64) / 10.0).round() as usize;
            assert_eq!(cells(&s, 0.01), (want, want), "{d} mm");
        }
    }

    #[test]
    fn rect_regression_mesh_and_boundary_order() {
        let combos = [
            [Fire, Adiabatic, Ambient, Ambient],
            [Fire, Fire, Ambient, Fire],
            [Fire, Fire, Fire, Fire],
            [Adiabatic, Fire, Adiabatic, Ambient],
        ];
        for x in combos {
            let s = rect4(0.3, 0.6, x);
            assert!(s.mesh(0.01) == Mesh::rectangle(0.3, 0.6, 30, 60));
            let want: Vec<usize> = (0..4).filter(|&i| x[i] != Adiabatic).collect();
            let got: Vec<usize> = s.boundaries().iter().map(|(i, _)| *i).collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn mesh_matches_cell_size() {
        let s = fire_bottom();
        assert_eq!(cells(&s, 0.01), (30, 60));
        assert_eq!(cells(&s, 0.0125), (24, 48));
        let m = s.mesh(0.01);
        assert_eq!(m.nodes.len(), 31 * 61);
        assert_eq!(m.triangles.len(), 2 * 30 * 60);
        let last = m.nodes.last().unwrap();
        assert!((last[0] - 0.3).abs() < 1e-12 && (last[1] - 0.6).abs() < 1e-12);
    }

    #[test]
    fn boundaries_follow_exposure() {
        let bcs = fire_bottom().boundaries();
        let faces: Vec<usize> = bcs.iter().map(|(f, _)| *f).collect();
        assert_eq!(faces, [face::BOTTOM, face::TOP, face::LEFT]);
        let Boundary::Convection { h, emissivity, gas } = bcs[0].1 else {
            panic!("expected convection");
        };
        assert_eq!((h, emissivity), (25.0, 0.7));
        assert!(matches!(gas, Gas::Iso834));
        let Boundary::Convection { h, gas, .. } = bcs[1].1 else {
            panic!("expected convection");
        };
        assert_eq!(h, 4.0);
        assert!(matches!(gas, Gas::Constant(t) if t == 20.0));
    }

    #[test]
    fn convection_coefficient_depends_on_the_fire() {
        use crate::fire::{GrowthRate, Parametric};
        let parametric = Parametric::new(0.04, 1160.0, 200.0, GrowthRate::Medium).unwrap();
        for (fire, want) in [
            (Gas::Parametric(parametric), 35.0),
            (Gas::Iso834, 25.0),
            (Gas::AstmE119, 25.0),
        ] {
            for (i, bc) in fire_bottom().boundaries_for(fire) {
                let Boundary::Convection { h, gas, .. } = bc else {
                    panic!("expected convection");
                };
                if i == face::BOTTOM {
                    assert_eq!((h, gas), (want, fire));
                } else {
                    assert_eq!((h, gas), (4.0, Gas::Constant(20.0)));
                }
            }
        }
    }

    #[test]
    fn degenerate_tee_is_the_rectangle() {
        let t = Section::tee(0.2, 0.15, 0.2, 0.5).unwrap();
        let mut ed = t.edges().to_vec();
        for edge in &mut ed {
            if edge.exposure == Adiabatic {
                edge.exposure = Fire;
            }
        }
        let t = Section::new(ed).unwrap();
        assert_eq!(t.edges(), Section::rect(0.2, 0.5).unwrap().edges());
    }

    #[test]
    fn degenerate_i_is_the_rectangle() {
        let i = Section::i_beam(0.2, 0.1, 0.2, 0.2, 0.1, 0.5).unwrap();
        assert_eq!(i, Section::rect(0.2, 0.5).unwrap());
    }

    #[test]
    fn i_beam_with_zero_web_height_stacks_the_flanges() {
        // Equal widths: the stacked flanges are exactly the default rectangle.
        let i = Section::i_beam(0.2, 0.25, 0.1, 0.2, 0.25, 0.5).unwrap();
        assert_eq!(i, Section::rect(0.2, 0.5).unwrap());
        // 0.1 + 0.2 > 0.3 in floats, still a valid zero web; unequal flanges.
        let i = Section::i_beam(0.3, 0.1, 0.1, 0.2, 0.2, 0.3).unwrap();
        assert_eq!(i.edges().len(), 8);
        assert!((area(&i) - (0.3 * 0.1 + 0.2 * 0.2)).abs() < 1e-12);
        // Clearly too tall still fails.
        assert_eq!(
            Section::i_beam(0.3, 0.1, 0.1, 0.2, 0.2, 0.29),
            Err(SectionError::FlangesTooTall)
        );
    }

    #[test]
    fn orientation_is_robust_far_from_the_origin() {
        let cw = |x0: f64, y0: f64| {
            vec![
                e(x0, y0, Fire),
                e(x0, y0 + 1.0, Ambient),
                e(x0 + 2.0, y0 + 1.0, Adiabatic),
                e(x0 + 2.0, y0, Fire),
            ]
        };
        let near = Section::new(cw(0.0, 0.0)).unwrap();
        let far = Section::new(cw(1e6, 1e6)).unwrap();
        assert_eq!(far, near);
    }

    #[test]
    fn tee_with_flange_as_tall_as_section_is_a_rectangle() {
        let t = Section::tee(0.3, 0.6, 0.1, 0.6).unwrap();
        let want = vec![
            e(0.0, 0.0, Fire),
            e(0.3, 0.0, Adiabatic),
            e(0.3, 0.6, Ambient),
            e(0.0, 0.6, Adiabatic),
        ];
        assert_eq!(t.edges(), want);
    }

    /// Edges as (start, end, exposure) segments, to build reversed outlines independently.
    fn segments(s: &Section) -> Vec<([f64; 2], [f64; 2], Exposure)> {
        let ed = s.edges();
        (0..ed.len())
            .map(|i| (ed[i].start, ed[(i + 1) % ed.len()].start, ed[i].exposure))
            .collect()
    }

    #[test]
    fn clockwise_input_is_reversed_with_exposures_on_the_same_edges() {
        let t = Section::tee(1.0, 0.25, 0.5, 1.0).unwrap();
        // Walk the segments backwards, each one flipped: a clockwise outline.
        let cw: Vec<Edge> = segments(&t)
            .iter()
            .rev()
            .map(|&(_, q, x)| Edge {
                start: q,
                exposure: x,
            })
            .collect();
        assert_eq!(Section::new(cw).unwrap(), t);
        let r = rect4(2.0, 1.0, [Fire, Adiabatic, Ambient, Fire]);
        let cw = vec![
            e(0.0, 0.0, Fire),
            e(0.0, 1.0, Ambient),
            e(2.0, 1.0, Adiabatic),
            e(2.0, 0.0, Fire),
        ];
        assert_eq!(Section::new(cw).unwrap(), r);
    }

    #[test]
    fn start_is_the_lowest_then_leftmost_vertex() {
        let t = Section::tee(1.0, 0.25, 0.5, 1.0).unwrap();
        for k in 1..8 {
            let mut ed = t.edges().to_vec();
            ed.rotate_left(k);
            assert_eq!(Section::new(ed).unwrap(), t, "rotation {k}");
        }
        assert_eq!(t.edges()[0].start, [0.25, 0.0]);
    }

    #[test]
    fn section_is_translated_to_the_origin() {
        let t = Section::tee(1.0, 0.25, 0.5, 1.0).unwrap();
        let moved: Vec<Edge> = t
            .edges()
            .iter()
            .map(|d| e(d.start[0] + 4.0, d.start[1] - 2.0, d.exposure))
            .collect();
        assert_eq!(Section::new(moved).unwrap(), t);
    }

    #[test]
    fn collinear_edges_with_same_exposure_merge() {
        let s = Section::new(vec![
            e(0.0, 0.0, Fire),
            e(0.5, 0.0, Fire),
            e(1.0, 0.0, Fire),
            e(1.0, 1.0, Ambient),
            e(0.0, 1.0, Fire),
        ])
        .unwrap();
        assert_eq!(s, rect4(1.0, 1.0, [Fire, Fire, Ambient, Fire]));
    }

    #[test]
    fn collinear_edges_with_different_exposure_stay() {
        let s = Section::new(vec![
            e(0.0, 0.0, Fire),
            e(0.5, 0.0, Adiabatic),
            e(1.0, 0.0, Fire),
            e(1.0, 1.0, Ambient),
            e(0.0, 1.0, Fire),
        ])
        .unwrap();
        assert_eq!(s.edges().len(), 5);
        assert_eq!(exposures(&s), [Fire, Adiabatic, Fire, Ambient, Fire]);
    }

    #[test]
    fn zero_length_edges_are_dropped() {
        let s = Section::new(vec![
            e(0.0, 0.0, Fire),
            e(1.0, 0.0, Adiabatic),
            e(1.0, 0.0, Fire),
            e(1.0, 1.0, Ambient),
            e(0.0, 1.0, Fire),
        ])
        .unwrap();
        assert_eq!(s, rect4(1.0, 1.0, [Fire, Fire, Ambient, Fire]));
    }

    #[test]
    fn templates_have_the_expected_shape() {
        let (bf, hf, bw, h) = (0.6, 0.12, 0.2, 0.5);
        let t = Section::tee(bf, hf, bw, h).unwrap();
        assert_eq!(t.edges().len(), 8);
        assert!((area(&t) - (bf * hf + bw * (h - hf))).abs() < 1e-12);
        // Web bottom, web right, underside right, end right, top, end left, underside left, web left.
        assert_eq!(
            exposures(&t),
            [Fire, Fire, Fire, Adiabatic, Ambient, Adiabatic, Fire, Fire]
        );

        let (bft, hft, bw, bfb, hfb, h) = (0.4, 0.1, 0.15, 0.3, 0.08, 0.6);
        let i = Section::i_beam(bft, hft, bw, bfb, hfb, h).unwrap();
        assert_eq!(i.edges().len(), 12);
        let want = bft * hft + bfb * hfb + bw * (h - hft - hfb);
        assert!((area(&i) - want).abs() < 1e-12);
        let top = i
            .edges()
            .iter()
            .position(|d| d.exposure == Ambient)
            .unwrap();
        assert_eq!(
            i.edges().iter().filter(|d| d.exposure == Ambient).count(),
            1
        );
        assert_eq!(i.edges()[top].start[1], h);
        assert!(i.edges().iter().all(|d| d.exposure != Adiabatic));

        let r = Section::rect(0.3, 0.6).unwrap();
        assert_eq!(exposures(&r), [Fire, Fire, Ambient, Fire]);
        let s = Section::slab(0.2).unwrap();
        assert_eq!(exposures(&s), [Fire, Adiabatic, Ambient, Adiabatic]);
        assert_eq!(cells(&s, 0.002), (5, 100));
        assert_eq!(s.edges()[1].start, [SLAB_STRIP, 0.0]);
    }

    #[test]
    fn every_error_variant_is_reachable() {
        let rect = |b: f64, h: f64| {
            vec![
                e(0.0, 0.0, Fire),
                e(b, 0.0, Fire),
                e(b, h, Fire),
                e(0.0, h, Fire),
            ]
        };
        // NonFinite
        assert_eq!(
            Section::new(rect(f64::NAN, 1.0)),
            Err(SectionError::NonFinite)
        );
        // TooFewEdges
        assert_eq!(
            Section::new(vec![
                e(0.0, 0.0, Fire),
                e(1.0, 0.0, Fire),
                e(1.0, 1.0, Fire)
            ]),
            Err(SectionError::TooFewEdges)
        );
        // NotOrthogonal
        let mut ed = rect(1.0, 1.0);
        ed[3].start = [0.0, 1.5];
        assert_eq!(
            Section::new(ed),
            Err(SectionError::NotOrthogonal { edge: 2 })
        );
        // SelfIntersecting: an arm crossing the bottom edge ...
        let cross = vec![
            e(0.0, 0.0, Fire),
            e(4.0, 0.0, Fire),
            e(4.0, 3.0, Fire),
            e(2.0, 3.0, Fire),
            e(2.0, -1.0, Fire),
            e(1.0, -1.0, Fire),
            e(1.0, 1.0, Fire),
            e(0.0, 1.0, Fire),
        ];
        assert!(matches!(
            Section::new(cross),
            Err(SectionError::SelfIntersecting { a, b }) if a < b
        ));
        // ... and a spike doubling back on itself.
        let spike = vec![
            e(0.0, 0.0, Fire),
            e(2.0, 0.0, Fire),
            e(1.0, 0.0, Fire),
            e(1.0, 1.0, Fire),
            e(0.0, 1.0, Fire),
        ];
        assert!(matches!(
            Section::new(spike),
            Err(SectionError::SelfIntersecting { .. })
        ));
        // NoFireEdge
        let mut ed = rect(1.0, 1.0);
        ed.iter_mut().for_each(|d| d.exposure = Ambient);
        assert_eq!(Section::new(ed), Err(SectionError::NoFireEdge));
        // InvalidDimension
        assert_eq!(
            Section::rect(0.0, 1.0),
            Err(SectionError::InvalidDimension { name: "b" })
        );
        assert_eq!(
            Section::tee(0.3, 0.1, f64::NAN, 0.5),
            Err(SectionError::InvalidDimension { name: "bw" })
        );
        // WebWiderThanFlange
        assert_eq!(
            Section::tee(0.2, 0.1, 0.3, 0.5),
            Err(SectionError::WebWiderThanFlange)
        );
        // FlangesTooTall
        assert_eq!(
            Section::tee(0.3, 0.6, 0.1, 0.5),
            Err(SectionError::FlangesTooTall)
        );
        // DetailTooSmall
        assert_eq!(Section::rect(1e-7, 0.5), Err(SectionError::DetailTooSmall));
    }

    #[test]
    fn details_thinner_than_min_gap_are_rejected() {
        let bad = [
            // Tiny sections, down to where the area underflows.
            Section::rect(1e-17, 1e-17),
            Section::rect(1e-163, 1e-163),
            Section::slab(1e-17),
            Section::slab(1e-163),
            Section::tee(3e-17, 1e-17, 1e-17, 5e-17),
            Section::tee(3e-163, 1e-163, 1e-163, 5e-163),
            Section::i_beam(3e-17, 1e-17, 1e-17, 3e-17, 1e-17, 5e-17),
            Section::i_beam(3e-163, 1e-163, 1e-163, 3e-163, 1e-163, 5e-163),
            // Slivers in normal-size sections: bf-bw, h-hf, thin hf, bft-bfb.
            Section::tee(0.48, 0.1, 0.48 - 1e-16, 0.5),
            Section::tee(0.3, 0.5 - 1e-16, 0.1, 0.5),
            Section::tee(0.3, 1e-16, 0.1, 0.5),
            Section::i_beam(0.3 + 1e-16, 0.1, 0.1, 0.3, 0.1, 0.5),
        ];
        for (i, got) in bad.into_iter().enumerate() {
            assert_eq!(got, Err(SectionError::DetailTooSmall), "case {i}");
        }
    }

    #[test]
    fn details_from_min_gap_up_and_exact_equalities_are_accepted() {
        let good = [
            Section::rect(1e-5, 1e-5),
            Section::tee(0.3, 1e-5, 0.1, 0.5),
            // Exact equality: bw == bf, hf == h, zero web.
            Section::tee(0.3, 0.1, 0.3, 0.5),
            Section::tee(0.3, 0.5, 0.1, 0.5),
            Section::i_beam(0.3, 0.25, 0.1, 0.3, 0.25, 0.5),
        ];
        for (i, got) in good.into_iter().enumerate() {
            assert!(got.is_ok(), "case {i}: {got:?}");
        }
    }

    #[test]
    fn errors_display_and_are_std_errors() {
        let err: Box<dyn std::error::Error> = Box::new(SectionError::NoFireEdge);
        assert!(err.to_string().contains("fire"));
    }

    #[test]
    #[should_panic(expected = "cell must be finite and positive")]
    fn cell_must_be_positive() {
        fire_bottom().mesh(0.0);
    }

    #[test]
    fn oversized_cell_still_gets_n_min_cells() {
        // The old "cell too large" panic is unreachable: N_MIN wins over round(b/cell).
        let s = fire_bottom();
        assert_eq!(cells(&s, 1.0), (N_MIN, N_MIN));
        assert!(s.mesh(1.0) == Mesh::rectangle(0.3, 0.6, N_MIN, N_MIN));
    }

    #[test]
    fn polygon_meshes_have_exact_area() {
        let l = Section::new(vec![
            e(0.0, 0.0, Fire),
            e(0.3, 0.0, Fire),
            e(0.3, 0.1, Fire),
            e(0.1, 0.1, Fire),
            e(0.1, 0.4, Fire),
            e(0.0, 0.4, Fire),
        ])
        .unwrap();
        for s in [
            Section::tee(0.6, 0.12, 0.2, 0.5).unwrap(),
            Section::i_beam(0.4, 0.1, 0.15, 0.3, 0.08, 0.6).unwrap(),
            l,
        ] {
            let m = s.mesh(0.02);
            let total: f64 = (0..m.triangles.len()).map(|k| m.signed_area(k)).sum();
            assert!((total - area(&s)).abs() < 1e-12 * area(&s));
            // every polygon edge has boundary segments
            for k in 0..s.edges().len() {
                assert!(m.boundary.iter().any(|b| b.edge == k), "edge {k}");
            }
        }
    }

    #[test]
    fn tee_solves_hotter_at_the_web_bottom_than_in_the_core() {
        use crate::thermal2d::solve;
        let s = Section::tee(0.4, 0.1, 0.2, 0.4).unwrap();
        let m = s.mesh(0.02);
        let mut last = Vec::new();
        solve(
            &m,
            &DEFAULT_CONCRETE,
            T_INITIAL,
            &s.boundaries(),
            DT,
            120,
            |n, t| {
                if n == 120 {
                    last = t.to_vec();
                }
            },
        )
        .unwrap();
        assert!(last.iter().all(|t| t.is_finite()));
        let at = |x: f64, y: f64| {
            let k = (0..m.nodes.len())
                .min_by(|&a, &b| {
                    let d = |k: usize| (m.nodes[k][0] - x).hypot(m.nodes[k][1] - y);
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            last[k]
        };
        // web bottom centre vs web core 50 mm below the flange
        assert!(at(0.2, 0.0) > at(0.2, 0.25) + 50.0);
    }

    /// Old structured-grid interpolation (rectangle only), kept as the reference.
    fn structured_interpolate(s: &Section, cell: f64, t: &[f64], x: f64, y: f64) -> f64 {
        let (nx, ny) = cells(s, cell);
        let (b, h) = size_of(s);
        let (hx, hy) = (b / nx as f64, h / ny as f64);
        let i = ((x / hx).floor().max(0.0) as usize).min(nx - 1);
        let j = ((y / hy).floor().max(0.0) as usize).min(ny - 1);
        let (u, v) = (x / hx - i as f64, y / hy - j as f64);
        let id = |i: usize, j: usize| t[j * (nx + 1) + i];
        let (t0, t1, t2, t3) = (id(i, j), id(i + 1, j), id(i, j + 1), id(i + 1, j + 1));
        if u >= v {
            t0 + (t1 - t0) * u + (t3 - t1) * v
        } else {
            t0 + (t3 - t2) * u + (t2 - t0) * v
        }
    }

    #[test]
    fn mesh_interpolation_matches_structured_formula_on_rect() {
        let s = rect4(0.15, 0.6, [Fire, Adiabatic, Ambient, Ambient]);
        let cell = 0.6 / 9.0;
        assert_eq!(cells(&s, cell), (N_MIN, 9));
        let mesh = s.mesh(cell);
        // a non-linear field, so a wrong triangle split would show
        let t: Vec<f64> = mesh
            .nodes
            .iter()
            .map(|n| 20.0 + 900.0 * (-6.0 * n[1]).exp() * (1.0 + n[0] * n[0] * 20.0))
            .collect();
        for (x, y) in [
            (0.0, 0.0),
            (0.15, 0.6),
            (0.071, 0.333),
            (0.0213, 0.0667),
            (0.149, 0.01),
            (0.0375, 0.0333),
            (0.1, 0.5999),
        ] {
            let got = mesh.interpolate(&t, x, y).unwrap();
            let want = structured_interpolate(&s, cell, &t, x, y);
            assert!((got - want).abs() < 1e-9, "({x}, {y}): {got} vs {want}");
        }
    }
}
