//! Equivalent-wall profiles and per-edge setbacks for the generalized zone method.

use crate::mesh::Mesh;
use crate::section::{Edge, Exposure, Section, T_INITIAL};
use crate::standards::ec2_2004::{Aggregate, k_c, k_c_interpolation};

use super::super::ReducedSection;
use super::InputError;

/// Number of equally spaced zones per profile.
pub(super) const N: usize = 10;
const B11_CORRECTION: f64 = 1.0 - 0.2 / N as f64;

type Point = [f64; 2];
type MeshSample = (usize, [f64; 3]);

pub(super) struct Profiles {
    section: Section,
    edges: Vec<Profile>,
    /// A one-dimensional slab uses the literal equivalent-wall profile.
    pub literal_slab: bool,
    pub reentrant: bool,
}

struct Profile {
    edge: usize,
    opposite: Exit,
    width: f64,
    midpoint: Point,
    m: Point,
    tie: bool,
    samples: [MeshSample; N],
    at_m: MeshSample,
}

#[derive(Clone, Copy)]
struct Exit {
    edge: usize,
    distance: f64,
    exposed: bool,
}

impl Profiles {
    pub(super) fn new(section: Section, mesh: &Mesh, slab: bool) -> Result<Self, InputError> {
        let edges = section.edges();
        let mut profiles = Vec::new();
        let mut reentrant = false;
        for (i, a) in edges.iter().enumerate() {
            let b = &edges[(i + 1) % edges.len()];
            let c = &edges[(i + 2) % edges.len()];
            let ab = [b.start[0] - a.start[0], b.start[1] - a.start[1]];
            let bc = [c.start[0] - b.start[0], c.start[1] - b.start[1]];
            reentrant |= ab[0] * bc[1] - ab[1] * bc[0] < 0.0;
            if a.exposure == Exposure::Fire {
                profiles.push(Profile::new(edges, mesh, i)?);
            }
        }
        let literal_slab = slab && profiles.len() == 1;
        Ok(Self {
            section,
            edges: profiles,
            literal_slab,
            reentrant,
        })
    }

    pub(super) fn evaluate(&self, mesh: &Mesh, t: &[f64], aggregate: Aggregate) -> ZoneFrame {
        let cold = t.iter().all(|&value| value == T_INITIAL);
        let edges: Vec<_> = self
            .edges
            .iter()
            .map(|edge| edge.evaluate(mesh, t, aggregate, cold))
            .collect();
        let governing = edges
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.k_m.total_cmp(&b.k_m).then(a.edge.cmp(&b.edge)))
            .expect("validated section has a fire edge")
            .0;
        // Preserve the exact bands used for clipping for the per-minute display.
        let setbacks = (edges[governing].k_m > 0.0).then(|| {
            let mut widths = vec![0.0; self.section.edges().len()];
            for edge in &edges {
                widths[edge.edge] = edge.setback.expect("all reference strengths are positive");
            }
            widths
        });
        ZoneFrame {
            setbacks,
            edges,
            governing,
            cold,
            aggregate,
        }
    }

    pub(super) fn reduce(
        &self,
        mesh: &Mesh,
        frame: &ZoneFrame,
        scale: f64,
    ) -> Option<ReducedSection> {
        let setbacks = frame.setbacks.as_deref()?;
        let mut reduced = ReducedSection::from_setbacks(mesh, &self.section, setbacks);
        if scale != 1.0 {
            reduced.scale_width(scale);
        }
        Some(reduced)
    }
}

impl Profile {
    fn new(edges: &[Edge], mesh: &Mesh, edge: usize) -> Result<Self, InputError> {
        let a = edges[edge].start;
        let b = edges[(edge + 1) % edges.len()].start;
        let axis = usize::from(a[1] == b[1]);
        // The interior of the counter-clockwise section lies to the left.
        let inward = if axis == 1 {
            (b[0] - a[0]).signum()
        } else {
            (a[1] - b[1]).signum()
        };
        let midpoint = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
        let error = InputError::ZoneProfileOutsideMesh { edge };
        let (opposite, tie) =
            first_exit(edges, midpoint, axis, inward).ok_or_else(|| error.clone())?;
        let width = opposite.distance * if opposite.exposed { 0.5 } else { 1.0 };
        let point = |distance: f64| {
            let mut p = midpoint;
            p[axis] += inward * distance;
            p
        };
        let m = point(width);
        let locate = |p: Point| mesh.locate(p[0], p[1]).ok_or_else(|| error.clone());
        let mut samples = [(0, [0.0; 3]); N];
        for (i, sample) in samples.iter_mut().enumerate() {
            *sample = locate(point(width * (i as f64 + 0.5) / N as f64))?;
        }
        let at_m = locate(m)?;
        Ok(Self {
            edge,
            opposite,
            width,
            midpoint,
            m,
            tie,
            samples,
            at_m,
        })
    }

    fn evaluate(&self, mesh: &Mesh, t: &[f64], aggregate: Aggregate, cold: bool) -> EdgeZones {
        let sample = |(triangle, weights): MeshSample| {
            let [a, b, c] = mesh.triangles[triangle].map(|i| t[i]);
            // Preserve a uniform thermal plateau exactly, including k_c = 0 at 1200 °C.
            if a == b && b == c {
                a
            } else {
                mesh.eval(t, triangle, weights)
            }
        };
        let temperature = self.samples.map(sample);
        let factors = temperature.map(|value| k_c(value, aggregate));
        let theta_m = sample(self.at_m);
        let k_m = k_c(theta_m, aggregate);
        let mean = B11_CORRECTION * (factors.iter().sum::<f64>() / N as f64);
        let raw = (k_m > 0.0).then_some(self.width * (1.0 - mean / k_m));
        let setback = raw.map(|value| if cold { 0.0 } else { value.max(0.0) });
        EdgeZones {
            edge: self.edge,
            opposite: self.opposite,
            width: self.width,
            midpoint: self.midpoint,
            m: self.m,
            tie: self.tie,
            temperature,
            factors,
            theta_m,
            k_m,
            mean,
            raw,
            setback,
        }
    }
}

/// First perpendicular face reached by either one-sided limit of the ray.
fn first_exit(edges: &[Edge], midpoint: Point, axis: usize, inward: f64) -> Option<(Exit, bool)> {
    let tangent = 1 - axis;
    let coord = midpoint[tangent];
    // Snap only round-off-sized offsets when a midpoint should hit a vertex.
    let nearest = edges
        .iter()
        .map(|e| e.start[tangent])
        .min_by(|a, b| (a - coord).abs().total_cmp(&(b - coord).abs()))
        .unwrap_or(coord);
    let at = if (nearest - coord).abs() <= 16.0 * f64::EPSILON * coord.abs().max(nearest.abs()) {
        nearest
    } else {
        coord
    };
    let compare = |a: &Exit, b: &Exit| {
        a.distance
            .total_cmp(&b.distance)
            .then(b.exposed.cmp(&a.exposed))
            .then(a.edge.cmp(&b.edge))
    };
    let side = |lower: bool| {
        edges
            .iter()
            .zip(edges.iter().cycle().skip(1))
            .enumerate()
            .filter_map(|(edge, (a, b))| {
                let distance = inward * (a.start[axis] - midpoint[axis]);
                let (lo, hi) = (
                    a.start[tangent].min(b.start[tangent]),
                    a.start[tangent].max(b.start[tangent]),
                );
                let crosses = if lower {
                    lo < at && at <= hi
                } else {
                    lo <= at && at < hi
                };
                (a.start[axis] == b.start[axis] && crosses && distance > 0.0).then_some(Exit {
                    edge,
                    distance,
                    exposed: a.exposure == Exposure::Fire,
                })
            })
            .min_by(compare)
    };
    let a = side(true)?;
    let b = side(false)?;
    Some((
        if compare(&a, &b).is_le() { a } else { b },
        a.edge != b.edge,
    ))
}

pub(super) struct ZoneFrame {
    pub(super) setbacks: Option<Vec<f64>>,
    edges: Vec<EdgeZones>,
    governing: usize,
    cold: bool,
    aggregate: Aggregate,
}

impl ZoneFrame {
    pub(super) fn concrete_factor(&self) -> f64 {
        self.edges[self.governing].k_m
    }
}

struct EdgeZones {
    edge: usize,
    opposite: Exit,
    width: f64,
    midpoint: Point,
    m: Point,
    tie: bool,
    temperature: [f64; N],
    factors: [f64; N],
    theta_m: f64,
    k_m: f64,
    mean: f64,
    raw: Option<f64>,
    setback: Option<f64>,
}

impl ZoneFrame {
    pub(super) fn trace(&self, profiles: &Profiles) -> Vec<super::TraceStep> {
        use super::TraceStep as S;
        const B2: &str = "ec2_1_2.b_2";
        const B11: &str = "ec2_1_2.b_11";
        const B12: &str = "ec2_1_2.b_12";
        const GENERALIZED: &str = "calcina.zone_generalization";
        let governing = &self.edges[self.governing];
        let aggregate_column = match self.aggregate {
            Aggregate::Siliceous => 2.0,
            Aggregate::Calcareous => 5.0,
        };
        let mut steps = vec![
            S::new(
                "ec2_1_2.table_3_1",
                "concrete_strength_table_column",
                aggregate_column,
                "",
            ),
            S::new(
                GENERALIZED,
                "independent_edge_profiles",
                f64::from(!profiles.literal_slab),
                "",
            ),
            S::new(
                GENERALIZED,
                "reentrant_midpoint_profile_limit",
                f64::from(profiles.reentrant),
                "",
            ),
            S::new(
                GENERALIZED,
                "unheated_20c_exception",
                f64::from(self.cold),
                "",
            ),
            S::new(B11, "zone_count", N as f64, ""),
            S::new(B11, "zone_variation_factor", B11_CORRECTION, "").with("zone_count", N as f64),
            S::new(
                if profiles.literal_slab {
                    B2
                } else {
                    GENERALIZED
                },
                "governing_concrete_factor",
                governing.k_m,
                "",
            )
            .with("edge", governing.edge as f64),
        ];
        for edge in &self.edges {
            let i = edge.edge as f64;
            steps.extend([
                S::new(B2, "zone_profile_width", edge.width, "m")
                    .with("edge", i)
                    .with("continuous_thickness_m", edge.opposite.distance)
                    .with("opposite_edge", edge.opposite.edge as f64)
                    .with("opposite_fire", f64::from(edge.opposite.exposed))
                    .with("vertex_tiebreak", f64::from(edge.tie))
                    .with("midpoint_x_m", edge.midpoint[0])
                    .with("midpoint_y_m", edge.midpoint[1])
                    .with("reference_x_m", edge.m[0])
                    .with("reference_y_m", edge.m[1]),
                S::new(B2, "zone_reference_temperature", edge.theta_m, "°C").with("edge", i),
                S::new(
                    "ec2_1_2.table_3_1",
                    "zone_reference_concrete_factor",
                    edge.k_m,
                    "",
                )
                .with("edge", i)
                .interpolated(k_c_interpolation(edge.theta_m, self.aggregate))
                .with("temperature_c", edge.theta_m),
                S::new(B11, "zone_mean_concrete_factor", edge.mean, "").with("edge", i),
            ]);
            for (j, (&temperature, &factor)) in
                edge.temperature.iter().zip(&edge.factors).enumerate()
            {
                steps.push(
                    S::new("ec2_1_2.table_3_1", "zone_concrete_factor", factor, "")
                        .with("edge", i)
                        .interpolated(k_c_interpolation(temperature, self.aggregate))
                        .with("zone", j as f64 + 1.0)
                        .with("temperature_c", temperature)
                        .with("depth_m", edge.width * (j as f64 + 0.5) / N as f64),
                );
            }
            if let (Some(raw), Some(setback)) = (edge.raw, edge.setback) {
                steps.extend([
                    S::new(B12, "zone_raw_setback", raw, "m")
                        .with("edge", i)
                        .with("profile_width_m", edge.width)
                        .with("k_c_mean", edge.mean)
                        .with("k_c_m", edge.k_m),
                    S::new(GENERALIZED, "zone_applied_setback", setback, "m")
                        .with("edge", i)
                        .with("raw_setback_m", raw)
                        .with("unheated_20c_exception", f64::from(self.cold)),
                ]);
            } else {
                steps.push(
                    S::new(B12, "zone_setback_defined", 0.0, "")
                        .with("edge", i)
                        .with("k_c_m", edge.k_m),
                );
            }
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Exposure::{Ambient, Fire};

    fn outline(points: &[(Point, Exposure)]) -> Vec<Edge> {
        Section::new(
            points
                .iter()
                .map(|&(start, exposure)| Edge { start, exposure })
                .collect(),
        )
        .unwrap()
        .edges()
        .to_vec()
    }

    #[test]
    fn vertex_uses_the_shorter_continuous_path() {
        let edges = outline(&[
            ([0.0, 0.0], Fire),
            ([2.0, 0.0], Ambient),
            ([2.0, 1.0], Ambient),
            ([1.0, 1.0], Ambient),
            ([1.0, 2.0], Fire),
            ([0.0, 2.0], Ambient),
        ]);
        let (exit, tie) = first_exit(&edges, [1.0, 0.0], 1, 1.0).unwrap();
        assert!(tie && !exit.exposed);
        assert!((exit.distance - 1.0).abs() < 1e-12);
    }

    #[test]
    fn normal_stops_at_void_before_reentering_the_other_flange() {
        let section = Section::i_beam(0.6, 0.1, 0.2, 0.6, 0.1, 0.5).unwrap();
        let (exit, tie) = first_exit(section.edges(), [0.1, 0.0], 1, 1.0).unwrap();
        assert!(!tie && exit.exposed);
        assert!((exit.distance - 0.1).abs() < 1e-12);
    }

    #[test]
    fn same_length_vertex_tie_prefers_the_fire_edge() {
        let edges = outline(&[
            ([0.0, 0.0], Fire),
            ([2.0, 0.0], Ambient),
            ([2.0, 2.0], Ambient),
            ([1.0, 2.0], Fire),
            ([0.0, 2.0], Ambient),
        ]);
        let section = Section::new(edges).unwrap();
        let mesh = section.mesh(0.25);
        let profiles = Profiles::new(section, &mesh, false).unwrap();
        let base = &profiles.edges[0];
        assert!(base.tie && base.opposite.exposed);
        assert!((base.opposite.distance - 2.0).abs() < 1e-12);
        assert!((base.width - 1.0).abs() < 1e-12);
        let zone = profiles.evaluate(&mesh, &vec![20.0; mesh.nodes.len()], Aggregate::Siliceous);
        assert!(zone.trace(&profiles).iter().any(|s| {
            s.quantity == "zone_profile_width"
                && s.inputs
                    .iter()
                    .any(|input| input.quantity == "vertex_tiebreak" && input.value == 1.0)
        }));
    }
}
