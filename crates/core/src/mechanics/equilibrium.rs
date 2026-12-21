//! Strain compatibility and force equilibrium at the first concrete or GFRP limit.

use std::{f64::consts::PI, fmt};

use serde::Serialize;

use super::geometry::{AreaMoments, ReducedSection};
use crate::reinforcement::{Bar, ReinforcementMaterial};

/// EN 1992-1-1:2004 §3.1.7 rectangular stress block depth factor for f_ck ≤ 50 MPa.
pub(super) const LAMBDA: f64 = 0.8;
/// Ultimate compression strain of normal-strength concrete [–], Table 3.1.
pub(super) const ULTIMATE_STRAIN: f64 = 0.0035;
/// Maximum relative force imbalance at equilibrium [–].
const FORCE_TOLERANCE: f64 = 1e-9;
const MAX_ITERATIONS: usize = 128;

/// Direction of bending about the horizontal section axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bending {
    /// Top in compression, positive bending moment.
    Sagging,
    /// Bottom in compression, negative bending moment.
    Hogging,
}

/// A longitudinal bar and its effective properties for this equilibrium calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteelBar {
    /// Bar geometry, in the same section coordinate system as the concrete.
    pub bar: Bar,
    /// Young's modulus [Pa].
    pub elastic_modulus: f64,
    /// Yield strength [Pa].
    pub yield_strength: f64,
}

/// Effective longitudinal bar properties, held fixed during the search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarLaw {
    /// Elastic-perfectly plastic in both tension and compression.
    Steel(SteelBar),
    /// Linear elastic in tension up to rupture, ignored in compression.
    Gfrp {
        /// Bar geometry and original material.
        bar: Bar,
        /// Effective tensile modulus [Pa].
        elastic_modulus: f64,
        /// Effective tensile strength [Pa].
        tensile_strength: f64,
    },
}

/// Equivalent rectangular concrete block at a given extreme fibre strain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionBlock {
    /// Uniform compressive stress [Pa].
    pub stress: f64,
    /// Block depth divided by neutral axis depth [–].
    pub depth_factor: f64,
}

/// First material limit reached under strain compatibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitState {
    /// Concrete reaches its ultimate strain before any GFRP bar ruptures.
    ConcreteCrushing,
    /// At least one GFRP bar ruptures below the concrete strain limit.
    GfrpRupture,
    /// Concrete and at least one GFRP bar reach their limits together.
    Balanced,
}

/// State of a longitudinal bar, with compression positive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarResult {
    /// Longitudinal strain [–].
    pub strain: f64,
    /// Longitudinal stress [Pa].
    pub stress: f64,
    /// Longitudinal force [N].
    pub force: f64,
    /// Whether the elastic trial stress reaches the nonzero yield strength.
    pub yielded: bool,
    /// Whether this GFRP bar reaches its tensile limit at equilibrium.
    pub at_rupture: bool,
}

/// Concrete compression resultant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConcreteResult {
    /// Compression strain at the extreme fibre [–].
    pub strain: f64,
    /// Equivalent compression block used for this resultant.
    pub block: CompressionBlock,
    /// Gross area of the compression block [m²].
    pub area: f64,
    /// Coordinates of the block centroid [m].
    pub centroid: [f64; 2],
    /// Compression force [N].
    pub force: f64,
}

/// Bisection evidence for the final material and section configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Convergence {
    /// Initial neutral axis depth bracket [m].
    pub initial_depth_m: [f64; 2],
    /// Bisections performed [–], zero at the balanced depth or upper endpoint.
    pub iterations: usize,
    /// Maximum number of bisections [–].
    pub max_iterations: usize,
    /// Acceptance bound on the relative force residual [–].
    pub relative_tolerance: f64,
}

/// Internal forces and moment at equilibrium.
#[derive(Debug, Clone, PartialEq)]
pub struct Equilibrium {
    /// Material limit governing the strain distribution.
    pub limit_state: LimitState,
    /// Search that produced the accepted neutral axis.
    pub convergence: Convergence,
    /// Vertical coordinate of the extreme compression fibre of the reduced concrete [m].
    pub compression_y: f64,
    /// Neutral axis depth measured inward from the extreme compression fibre [m].
    pub neutral_axis_depth: f64,
    /// Signed bending moment, positive for sagging [N·m].
    pub moment: f64,
    /// Concrete compression resultant.
    pub concrete: ConcreteResult,
    /// Longitudinal bar results, in input order.
    pub bars: Vec<BarResult>,
    /// Signed sum of longitudinal forces, compression positive [N].
    pub force_residual: f64,
    /// Absolute force residual divided by the sum of absolute internal forces [–].
    pub relative_force_residual: f64,
}

/// Why the engine could not return a bending equilibrium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EquilibriumError {
    /// The reduced section has no concrete area.
    NoConcrete,
    /// The interval has no positive-depth equilibrium bracket.
    NoBracket,
    /// The search did not reach the force tolerance.
    DidNotConverge,
}

impl fmt::Display for EquilibriumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoConcrete => "the reduced section has no concrete area",
            Self::NoBracket => "no positive-depth neutral axis is bracketed",
            Self::DidNotConverge => "the neutral axis search did not reach force equilibrium",
        })
    }
}

impl std::error::Error for EquilibriumError {}

/// Solves uniaxial bending equilibrium with zero applied axial force.
///
/// The caller supplies the effective constant concrete block stress [Pa] and
/// fixed steel modulus and yield strength [Pa] per bar. Strains are linear
/// through the section and steel stress is elastic-perfectly plastic. The
/// concrete block is gross and its depth is 0.8 times the neutral axis depth.
/// Every supplied bar contributes, including those outside the retained
/// concrete. Temperature and selection of the material curves are upstream.
///
/// # Panics
///
/// Panics for a non-steel bar, non-finite or negative material properties,
/// or invalid bar geometry.
pub fn solve(
    section: &ReducedSection,
    bars: &[SteelBar],
    block_stress: f64,
    bending: Bending,
) -> Result<Equilibrium, EquilibriumError> {
    assert!(
        block_stress.is_finite() && block_stress >= 0.0,
        "block stress must be finite and nonnegative"
    );
    solve_with_laws(
        section,
        bars.iter().copied().map(BarLaw::Steel),
        ULTIMATE_STRAIN,
        |_| CompressionBlock {
            stress: block_stress,
            depth_factor: LAMBDA,
        },
        bending,
    )
}

/// Solves zero-axial-force bending up to concrete crushing or first GFRP rupture.
///
/// Supply the ultimate concrete strain [–] and a continuous equivalent block
/// law for positive extreme fibre strains up to that limit. The block covers
/// gross retained concrete. All bars keep their original coordinates, even
/// outside the reduced section. Zero stiffness or strength deactivates a bar.
///
/// # Panics
///
/// Panics for mismatched materials, invalid geometry, non-finite or negative
/// properties, a nonpositive ultimate strain or a depth factor outside (0, 1].
pub fn solve_with_laws(
    section: &ReducedSection,
    bars: impl IntoIterator<Item = BarLaw>,
    ultimate_strain: f64,
    block_at: impl Fn(f64) -> CompressionBlock,
    bending: Bending,
) -> Result<Equilibrium, EquilibriumError> {
    assert!(
        ultimate_strain.is_finite() && ultimate_strain > 0.0,
        "ultimate concrete strain must be finite and positive"
    );
    let [bottom, top] = section.y_bounds().ok_or(EquilibriumError::NoConcrete)?;
    let from_top = bending == Bending::Sagging;
    let (face_y, inward) = if from_top { (top, -1.0) } else { (bottom, 1.0) };
    let bars: Vec<_> = bars
        .into_iter()
        .map(|bar| BarAtDepth::new(bar, face_y, inward))
        .collect();

    // At c = 0 the block vanishes. A tensile GFRP bar can still limit
    // curvature, so even steel on the opposite face may remain elastic.
    let curvature_at_zero = rupture_curvature(&bars, 0.0);
    let lower_force: f64 = bars
        .iter()
        .map(|bar| bar.force_at_zero_depth(ultimate_strain, curvature_at_zero))
        .sum();
    if lower_force >= 0.0 {
        return Err(EquilibriumError::NoBracket);
    }
    let mut lower: f64 = 0.0;
    let mut upper = bars
        .iter()
        .map(|bar| bar.depth)
        .fold(top - bottom, f64::max);
    // The largest balanced depth is the transition for the entire section.
    // Below it the controlling layer can change as the neutral axis moves.
    let balanced_depth = bars
        .iter()
        .filter_map(|bar| {
            bar.rupture_strain()
                .map(|limit| bar.depth * ultimate_strain / (ultimate_strain + limit))
        })
        .fold(0.0, f64::max);
    let mut scratch = Vec::new();
    let mut evaluate = |depth: f64| {
        let (strain, limit_state) = if depth < balanced_depth {
            (
                (depth * rupture_curvature(&bars, depth)).min(ultimate_strain),
                LimitState::GfrpRupture,
            )
        } else if depth == balanced_depth {
            (ultimate_strain, LimitState::Balanced)
        } else {
            (ultimate_strain, LimitState::ConcreteCrushing)
        };
        let block = block_at(strain);
        assert!(
            block.stress.is_finite() && block.stress >= 0.0,
            "block stress must be finite and nonnegative"
        );
        assert!(
            block.depth_factor > 0.0 && block.depth_factor <= 1.0,
            "block depth factor must be in (0, 1]"
        );
        let moments =
            section.compression_moments(face_y, block.depth_factor * depth, from_top, &mut scratch);
        ForceState::at_depth(moments, block, &bars, depth, strain, limit_state)
    };

    let mut convergence = Convergence {
        initial_depth_m: [lower, upper],
        iterations: 0,
        max_iterations: MAX_ITERATIONS,
        relative_tolerance: FORCE_TOLERANCE,
    };
    // Probe the transition explicitly so a balanced solution does not depend
    // on which side happens to meet the residual tolerance first.
    if balanced_depth > 0.0 {
        let state = evaluate(balanced_depth);
        if state.relative_residual() <= FORCE_TOLERANCE {
            return state.finish(face_y, inward, &bars, convergence);
        }
        if state.residual > 0.0 {
            upper = balanced_depth;
        } else {
            lower = balanced_depth;
        }
        convergence.initial_depth_m = [lower, upper];
    }
    if upper != balanced_depth {
        let upper_state = evaluate(upper);
        if upper_state.relative_residual() <= FORCE_TOLERANCE {
            return upper_state.finish(face_y, inward, &bars, convergence);
        }
        if upper_state.residual < 0.0 {
            return Err(EquilibriumError::NoBracket);
        }
    }

    // Keep a sign bracket. A bar beyond the compression face stays compressed
    // but its stress can decrease with depth, so strict monotonicity is not assumed.
    for iterations in 1..=MAX_ITERATIONS {
        let mid = lower.midpoint(upper);
        if mid == lower || mid == upper {
            break;
        }
        let state = evaluate(mid);
        if state.relative_residual() <= FORCE_TOLERANCE {
            return state.finish(
                face_y,
                inward,
                &bars,
                Convergence {
                    iterations,
                    ..convergence
                },
            );
        }
        if state.residual < 0.0 {
            lower = mid;
        } else {
            upper = mid;
        }
    }
    Err(EquilibriumError::DidNotConverge)
}

struct BarAtDepth {
    depth: f64,
    area: f64,
    law: BarLaw,
}

impl BarAtDepth {
    fn new(law: BarLaw, face_y: f64, inward: f64) -> Self {
        let (bar, modulus, strength) = match law {
            BarLaw::Steel(steel) => {
                assert!(
                    matches!(steel.bar.material, ReinforcementMaterial::Steel {}),
                    "SteelBar requires steel reinforcement"
                );
                (steel.bar, steel.elastic_modulus, steel.yield_strength)
            }
            BarLaw::Gfrp {
                bar,
                elastic_modulus,
                tensile_strength,
            } => {
                assert!(
                    matches!(bar.material, ReinforcementMaterial::Gfrp { .. }),
                    "GFRP law requires GFRP reinforcement"
                );
                (bar, elastic_modulus, tensile_strength)
            }
        };
        assert!(
            bar.xy.iter().all(|v| v.is_finite()),
            "bar coordinates must be finite"
        );
        let diameter = bar.diameter;
        assert!(
            diameter.is_finite() && diameter > 0.0,
            "bar diameter must be finite and positive"
        );
        assert!(
            modulus.is_finite() && modulus >= 0.0,
            "bar modulus must be finite and nonnegative"
        );
        assert!(
            strength.is_finite() && strength >= 0.0,
            "bar strength must be finite and nonnegative"
        );
        Self {
            depth: inward * (bar.xy[1] - face_y),
            area: PI * (diameter / 2.0).powi(2),
            law,
        }
    }

    fn rupture_strain(&self) -> Option<f64> {
        match self.law {
            BarLaw::Gfrp {
                elastic_modulus,
                tensile_strength,
                ..
            } if elastic_modulus > 0.0 && tensile_strength > 0.0 => {
                Some(tensile_strength / elastic_modulus)
            }
            _ => None,
        }
    }

    fn force_at_zero_depth(&self, ultimate_strain: f64, curvature: f64) -> f64 {
        let strain = if curvature.is_finite() {
            -self.depth * curvature
        } else if self.depth == 0.0 {
            ultimate_strain
        } else {
            -f64::INFINITY.copysign(self.depth)
        };
        self.response(strain).force
    }

    fn at_depth(&self, depth: f64, concrete_strain: f64) -> BarResult {
        self.response(concrete_strain * (1.0 - self.depth / depth))
    }

    fn response(&self, strain: f64) -> BarResult {
        let (stress, yielded, at_rupture) = match self.law {
            BarLaw::Steel(SteelBar {
                elastic_modulus,
                yield_strength,
                ..
            }) => {
                let trial = if elastic_modulus == 0.0 {
                    0.0
                } else {
                    elastic_modulus * strain
                };
                (
                    trial.clamp(-yield_strength, yield_strength),
                    yield_strength > 0.0 && trial.abs() >= yield_strength,
                    false,
                )
            }
            BarLaw::Gfrp {
                elastic_modulus,
                tensile_strength,
                ..
            } => {
                if strain >= 0.0 || elastic_modulus == 0.0 || tensile_strength == 0.0 {
                    (0.0, false, false)
                } else {
                    // The strain plane already enforces rupture. Allow round-off
                    // when recovering the limiting stress from that plane.
                    let tension = -elastic_modulus * strain;
                    let at_limit = tension >= tensile_strength * (1.0 - 16.0 * f64::EPSILON);
                    (-tension.min(tensile_strength), false, at_limit)
                }
            }
        };
        BarResult {
            strain,
            stress,
            force: stress * self.area,
            yielded,
            at_rupture,
        }
    }
}

// For each active bar below the neutral axis, κ (d_i − c) ≤ f_fu,i / E_i.
fn rupture_curvature(bars: &[BarAtDepth], depth: f64) -> f64 {
    bars.iter()
        .filter(|bar| bar.depth > depth)
        .filter_map(|bar| {
            bar.rupture_strain()
                .map(|limit| limit / (bar.depth - depth))
        })
        .fold(f64::INFINITY, f64::min)
}

struct ForceState {
    depth: f64,
    strain: f64,
    limit_state: LimitState,
    block: CompressionBlock,
    moments: AreaMoments,
    concrete_force: f64,
    residual: f64,
    total_absolute_force: f64,
}

impl ForceState {
    fn at_depth(
        moments: AreaMoments,
        block: CompressionBlock,
        bars: &[BarAtDepth],
        depth: f64,
        strain: f64,
        limit_state: LimitState,
    ) -> Self {
        let concrete_force = block.stress * moments.area;
        let mut residual = concrete_force;
        let mut total_absolute_force = concrete_force;
        for bar in bars {
            let force = bar.at_depth(depth, strain).force;
            residual += force;
            total_absolute_force += force.abs();
        }
        Self {
            depth,
            strain,
            limit_state,
            block,
            moments,
            concrete_force,
            residual,
            total_absolute_force,
        }
    }

    fn relative_residual(&self) -> f64 {
        if self.total_absolute_force == 0.0 {
            0.0
        } else {
            self.residual.abs() / self.total_absolute_force
        }
    }

    fn finish(
        self,
        face_y: f64,
        inward: f64,
        bars: &[BarAtDepth],
        convergence: Convergence,
    ) -> Result<Equilibrium, EquilibriumError> {
        let Some(mut centroid) = self.moments.centroid() else {
            return Err(EquilibriumError::DidNotConverge);
        };
        centroid[1] += face_y;
        let results: Vec<_> = bars
            .iter()
            .map(|bar| bar.at_depth(self.depth, self.strain))
            .collect();
        // Sum moments about the compression fibre. first_moment[1] is already
        // relative to this ordinate. Moving the origin leaves the moment
        // invariant at exact force equilibrium.
        let mut moment = self.block.stress * self.moments.first_moment[1];
        for (bar, result) in bars.iter().zip(&results) {
            moment += result.force * inward * bar.depth;
        }
        Ok(Equilibrium {
            limit_state: self.limit_state,
            convergence,
            compression_y: face_y,
            neutral_axis_depth: self.depth,
            moment,
            concrete: ConcreteResult {
                strain: self.strain,
                block: self.block,
                area: self.moments.area,
                centroid,
                force: self.concrete_force,
            },
            bars: results,
            force_residual: self.residual,
            relative_force_residual: self.relative_residual(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Mesh;

    fn bar(y: f64, diameter: f64) -> SteelBar {
        SteelBar {
            bar: Bar {
                material: ReinforcementMaterial::Steel {},
                xy: [0.15, y],
                thermal_xy: [0.15, y],
                diameter,
            },
            elastic_modulus: 200e9,
            yield_strength: 500e6 / 1.15,
        }
    }

    fn assert_relative(got: f64, expected: f64) {
        assert!(
            (got - expected).abs() <= 1e-6 * expected.abs(),
            "{got} vs {expected}"
        );
    }

    fn assert_equilibrium(result: &Equilibrium, depth: f64, moment: f64) {
        eprintln!(
            "relative errors: depth {:.3e}, moment {:.3e}, force residual {:.3e}",
            ((result.neutral_axis_depth - depth) / depth).abs(),
            ((result.moment - moment) / moment).abs(),
            result.relative_force_residual,
        );
        assert_relative(result.neutral_axis_depth, depth);
        assert_relative(result.moment, moment);
        assert!(result.relative_force_residual <= 1e-9);
    }

    fn cold_section() -> ReducedSection {
        let mesh = Mesh::rectangle(0.3, 0.5, 5, 7);
        ReducedSection::from_isotherm(&mesh, &vec![20.0; mesh.nodes.len()], 500.0)
    }

    // Test law only. σ = 30 MPa (2u − u²), u = ε / 0.003. Integrate over
    // the rectangular compression zone, matching both force and first moment.
    fn parabola(strain: f64) -> CompressionBlock {
        let u = strain / 0.003;
        let mean = u - u * u / 3.0;
        let first = u / 3.0 - u * u / 12.0;
        let depth_factor = 2.0 * first / mean;
        CompressionBlock {
            stress: 30e6 * mean / depth_factor,
            depth_factor,
        }
    }

    // One equivalent bar per layer. Its area [m²] sets the axial force.
    fn gfrp(y: f64, area: f64, strength: f64) -> BarLaw {
        let mut geometry = bar(y, 2.0 * (area / PI).sqrt()).bar;
        geometry.material = ReinforcementMaterial::Gfrp {
            f_fu_mpa: strength / 1e6,
            e_f_mpa: 50_000.0,
            t_g_c: None,
            model: Default::default(),
        };
        BarLaw::Gfrp {
            bar: geometry,
            elastic_modulus: 50e9,
            tensile_strength: strength,
        }
    }

    fn assert_parabolic_equilibrium(eq: &Equilibrium, depth: f64, moment: f64) {
        assert_equilibrium(eq, depth, moment);
        // Peak relative errors for depth and moment: 7.451e-10 each.
        assert!((eq.neutral_axis_depth / depth - 1.0).abs() < 9.4e-10);
        assert!((eq.moment / moment - 1.0).abs() < 9.4e-10);
    }

    #[test]
    fn crushing_precedes_gfrp_rupture_and_ignores_compression_gfrp() {
        // c = 150 mm, ε_f = −0.006. C = 300 × 150 × 20 = 900 kN,
        // T = 3000 × 300 = 900 kN. C acts at 3c/8 = 56.25 mm.
        let bars = [gfrp(0.05, 3000e-6, 600e6), gfrp(0.46, 500e-6, 600e6)];
        let eq = solve_with_laws(&cold_section(), bars, 0.003, parabola, Bending::Sagging).unwrap();
        assert_eq!(eq.limit_state, LimitState::ConcreteCrushing);
        assert_parabolic_equilibrium(&eq, 0.15, 354_375.0);
        assert_relative(eq.concrete.strain, 0.003);
        assert_relative(eq.bars[0].stress, -300e6);
        assert_relative(eq.concrete.force, 900e3);
        assert!(eq.bars[1].strain > 0.0);
        assert_eq!(eq.bars[1].force, 0.0);
        assert!(eq.bars.iter().all(|b| !b.yielded && !b.at_rupture));
    }

    #[test]
    fn rupture_reduces_concrete_strain_and_changes_the_lever_arm_for_both_signs() {
        // c = 50 mm, ε_c = 0.012 × 50/400 = 0.0015. The parabola
        // averages 12.5 MPa and acts at 0.35c. C = T = 187.5 kN.
        for (bending, y, sign) in [
            (Bending::Sagging, 0.05, 1.0),
            (Bending::Hogging, 0.45, -1.0),
        ] {
            let bars = [gfrp(y, 312.5e-6, 600e6)];
            let eq = solve_with_laws(&cold_section(), bars, 0.003, parabola, bending).unwrap();
            assert_eq!(eq.limit_state, LimitState::GfrpRupture);
            assert_parabolic_equilibrium(&eq, 0.05, sign * 81_093.75);
            assert_relative(eq.concrete.strain, 0.0015);
            assert_relative(eq.concrete.block.depth_factor, 0.7);
            assert_relative(eq.concrete.force, 187_500.0);
            assert_relative(eq.bars[0].strain, -0.012);
            assert_relative(eq.bars[0].stress, -600e6);
            assert!(eq.bars[0].at_rupture && !eq.bars[0].yielded);
        }
    }

    #[test]
    fn hybrid_changes_governing_layer_and_keeps_steel_elastic_at_rupture() {
        // At the balanced depth the deeper GFRP controls (127.36 vs 125 mm).
        // At c = 75 mm, κ = 0.02/m, the shallower bar ruptures first.
        // T [kN] = 75 + 93.75 + 112.5 = C = 300 × 75 × 12.5 / 1000.
        // M [N·m] = 75×375 + 93.75×450 + 112.5×150 − 281.25×26.25.
        let bars = [
            gfrp(0.125, 250e-6, 300e6),
            gfrp(0.05, 250e-6, 380e6),
            BarLaw::Steel(bar(0.35, 2.0 * (375e-6 / PI).sqrt())),
        ];
        let eq = solve_with_laws(&cold_section(), bars, 0.003, parabola, Bending::Sagging).unwrap();
        assert_eq!(eq.limit_state, LimitState::GfrpRupture);
        assert_parabolic_equilibrium(&eq, 0.075, 79_804.687_5);
        assert_relative(eq.concrete.strain, 0.0015);
        assert_relative(eq.concrete.force, 281_250.0);
        assert_relative(eq.bars[0].force, -75_000.0);
        assert_relative(eq.bars[1].force, -93_750.0);
        assert_relative(eq.bars[2].force, -112_500.0);
        assert!(eq.bars[0].at_rupture && !eq.bars[1].at_rupture);
        assert!(!eq.bars[2].yielded);
    }

    #[test]
    fn hybrid_bracket_keeps_steel_outside_the_reduced_face_elastic() {
        let mesh = Mesh::rectangle(0.3, 0.5, 2, 3);
        let temperature: Vec<_> = mesh.nodes.iter().map(|p| 20.0 + 1200.0 * p[1]).collect();
        let section = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        // The retained face is at y = 400 mm. Assuming yielded compression
        // steel at c → 0 would incorrectly reject the bracket (500 > 487.5 kN).
        // At c = 40 mm, ε_c = 0.0015. C_s = 337.5 kN and C_c = 150 kN.
        let mut steel = bar(0.405, 2.0 * (1000e-6 / PI).sqrt());
        steel.yield_strength = 500e6;
        let bars = [BarLaw::Steel(steel), gfrp(0.04, 812.5e-6, 600e6)];
        let eq = solve_with_laws(&section, bars, 0.003, parabola, Bending::Sagging).unwrap();
        assert_eq!(eq.limit_state, LimitState::GfrpRupture);
        assert_parabolic_equilibrium(&eq, 0.04, 175_087.5);
        assert_relative(eq.bars[0].force, 337_500.0);
        assert!(!eq.bars[0].yielded && eq.bars[1].at_rupture);
    }

    #[test]
    fn balanced_failure_identifies_all_simultaneous_ruptures() {
        // c = 450 × 0.003 / (0.003 + 0.012) = 90 mm, C = T = 540 kN.
        let bars = [gfrp(0.05, 450e-6, 600e6); 2];
        let eq = solve_with_laws(&cold_section(), bars, 0.003, parabola, Bending::Sagging).unwrap();
        assert_eq!(eq.limit_state, LimitState::Balanced);
        assert!(eq.bars.iter().all(|b| b.at_rupture));
        assert_parabolic_equilibrium(&eq, 0.09, 224_775.0);
    }

    #[test]
    fn inactive_gfrp_neither_limits_curvature_nor_supplies_tension() {
        let section = cold_section();
        let BarLaw::Gfrp { bar: geometry, .. } = gfrp(0.01, 500e-6, 600e6) else {
            unreachable!()
        };
        for (elastic_modulus, tensile_strength) in [(0.0, 0.0), (0.0, 600e6), (50e9, 0.0)] {
            let inactive = BarLaw::Gfrp {
                bar: geometry,
                elastic_modulus,
                tensile_strength,
            };
            assert_eq!(
                solve_with_laws(&section, [inactive], 0.003, parabola, Bending::Sagging),
                Err(EquilibriumError::NoBracket)
            );
            let bars = [inactive, gfrp(0.05, 312.5e-6, 600e6)];
            let eq = solve_with_laws(&section, bars, 0.003, parabola, Bending::Sagging).unwrap();
            assert_parabolic_equilibrium(&eq, 0.05, 81_093.75);
            assert_eq!(eq.bars[0].force, 0.0);
            assert!(!eq.bars[0].at_rupture && eq.bars[1].at_rupture);
        }
    }

    #[test]
    #[should_panic(expected = "SteelBar requires steel reinforcement")]
    fn steel_law_rejects_a_gfrp_bar_even_when_constructed_directly() {
        let mut input = bar(0.05, 0.016);
        input.bar.material = ReinforcementMaterial::Gfrp {
            f_fu_mpa: 900.0,
            e_f_mpa: 48000.0,
            t_g_c: None,
            model: Default::default(),
        };
        let _ = solve(&cold_section(), &[input], 20e6, Bending::Sagging);
    }

    #[test]
    fn uniform_cold_field_matches_singly_reinforced_rectangle_for_both_signs() {
        let section = cold_section();
        let strength = 20e6;
        let steel = bar(0.05, 0.025);
        // All tension steel yields. Balance As fyd against b (0.8 c) fcd.
        let tension = PI * 0.0125_f64.powi(2) * (500e6 / 1.15);
        let depth = tension / (0.3 * 0.8 * strength);
        let moment = tension * (0.45 - 0.4 * depth);
        for (bending, y, sign) in [
            (Bending::Sagging, 0.05, 1.0),
            (Bending::Hogging, 0.45, -1.0),
        ] {
            let result = solve(&section, &[bar(y, steel.bar.diameter)], strength, bending).unwrap();
            assert_equilibrium(&result, depth, sign * moment);
            assert!(result.bars[0].yielded);
            assert_relative(result.bars[0].force, -tension);
        }
    }

    #[test]
    fn imposed_hot_band_moves_the_compression_face() {
        let mesh = Mesh::rectangle(0.3, 0.5, 2, 3);
        let temperature: Vec<_> = mesh.nodes.iter().map(|p| 20.0 + 1200.0 * p[1]).collect();
        let section = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        let result = solve(&section, &[bar(0.05, 0.025)], 30e6, Bending::Sagging).unwrap();
        // Concrete survives up to y = 0.4 m, so d = 0.35 m.
        let tension = PI * 0.0125_f64.powi(2) * (500e6 / 1.15);
        let depth = tension / (0.3 * 0.8 * 30e6);
        assert_relative(result.compression_y, 0.4);
        assert_equilibrium(&result, depth, tension * (0.35 - 0.4 * depth));
    }

    #[test]
    fn cold_rectangle_with_elastic_compression_steel_matches_quadratic() {
        let section = cold_section();
        let result = solve(
            &section,
            &[bar(0.05, 0.032), bar(0.46, 0.016)],
            20e6,
            Bending::Sagging,
        )
        .unwrap();
        // Gross block: k*c + L*(1-d'/c) = T, with yielded tension steel
        // and elastic compression steel. Multiplying by c gives a quadratic.
        let k = 20e6 * 0.3 * 0.8;
        let l = PI * 0.008_f64.powi(2) * 200e9 * 0.0035;
        let tension = PI * 0.016_f64.powi(2) * (500e6 / 1.15);
        let b = l - tension;
        let depth = (-b + (b * b + 4.0 * k * l * 0.04).sqrt()) / (2.0 * k);
        let compression_steel = l * (1.0 - 0.04 / depth);
        let moment = tension * 0.45 - compression_steel * 0.04 - k * depth * 0.4 * depth;
        assert_equilibrium(&result, depth, moment);
        assert_relative(result.concrete.area, 0.3 * 0.8 * depth);
        assert_relative(result.concrete.centroid[1], 0.5 - 0.4 * depth);
        assert!(result.bars[0].yielded);
        assert!(!result.bars[1].yielded);
        assert_relative(result.bars[1].force, compression_steel);
        assert_relative(result.bars[1].stress, 200e9 * 0.0035 * (1.0 - 0.04 / depth));
    }

    #[test]
    fn keeps_tension_bar_beyond_the_reduced_depth() {
        let mesh = Mesh::rectangle(0.3, 0.5, 2, 4);
        let temperature: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| 500.0 + 1000.0 * (0.375 - p[1]))
            .collect();
        let section = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        let diameter = 0.04;
        let concrete_force = 350e6 * PI * (diameter / 2.0_f64).powi(2);
        let result = solve(
            &section,
            &[bar(0.05, diameter)],
            concrete_force / (0.3 * 0.125),
            Bending::Sagging,
        )
        .unwrap();
        // At c = 0.3 the block covers all the concrete and the bar at d = 0.45
        // has strain -0.00175, so its stress is -350 MPa.
        assert_equilibrium(&result, 0.3, concrete_force * (0.45 - 0.0625));
    }

    #[test]
    fn sums_disconnected_concrete_with_one_neutral_axis() {
        let mesh = Mesh::rectangle(0.5, 0.5, 4, 3);
        let temperature: Vec<_> = mesh
            .nodes
            .iter()
            .map(|p| 500.0 + 2000.0 * (p[0].min(0.5 - p[0]) - 0.125))
            .collect();
        let section = ReducedSection::from_isotherm(&mesh, &temperature, 500.0);
        let result = solve(&section, &[bar(0.05, 0.025)], 20e6, Bending::Sagging).unwrap();
        // Each side strip is 0.125 m wide, so both share a 0.25 m effective width.
        let tension = PI * 0.0125_f64.powi(2) * (500e6 / 1.15);
        let depth = tension / (0.25 * 0.8 * 20e6);
        assert_equilibrium(&result, depth, tension * (0.45 - 0.4 * depth));
        assert_relative(result.concrete.centroid[0], 0.25);
    }

    #[test]
    fn distinguishes_no_concrete_from_no_bracket() {
        let mesh = Mesh::rectangle(0.3, 0.5, 2, 2);
        let empty = ReducedSection::from_isotherm(&mesh, &vec![500.0; mesh.nodes.len()], 500.0);
        assert_eq!(
            solve(&empty, &[bar(0.05, 0.025)], 20e6, Bending::Sagging),
            Err(EquilibriumError::NoConcrete)
        );
        assert_eq!(
            solve(&cold_section(), &[], 20e6, Bending::Sagging),
            Err(EquilibriumError::NoBracket)
        );
    }
}
