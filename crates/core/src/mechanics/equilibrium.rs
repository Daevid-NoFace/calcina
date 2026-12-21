//! Strain compatibility and force equilibrium with a rectangular compression block.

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
}

/// Concrete compression resultant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConcreteResult {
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
    /// Bisections performed [–], zero for an exact upper endpoint.
    pub iterations: usize,
    /// Maximum number of bisections [–].
    pub max_iterations: usize,
    /// Acceptance bound on the relative force residual [–].
    pub relative_tolerance: f64,
}

/// Internal forces and moment at equilibrium.
#[derive(Debug, Clone, PartialEq)]
pub struct Equilibrium {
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
    let [bottom, top] = section.y_bounds().ok_or(EquilibriumError::NoConcrete)?;
    let from_top = bending == Bending::Sagging;
    let (face_y, inward) = if from_top { (top, -1.0) } else { (bottom, 1.0) };
    let bars: Vec<_> = bars
        .iter()
        .map(|bar| BarAtDepth::new(bar, face_y, inward))
        .collect();

    // At depth zero the compression block vanishes. Evaluate the limiting steel
    // forces analytically, since the finite-depth strain formula divides by depth.
    let lower_force: f64 = bars.iter().map(BarAtDepth::force_at_zero_depth).sum();
    if lower_force >= 0.0 {
        return Err(EquilibriumError::NoBracket);
    }
    let mut lower: f64 = 0.0;
    let mut upper = bars
        .iter()
        .map(|bar| bar.depth)
        .fold(top - bottom, f64::max);
    let mut scratch = Vec::new();
    let mut evaluate = |depth: f64| {
        let moments = section.compression_moments(face_y, LAMBDA * depth, from_top, &mut scratch);
        ForceState::at_depth(moments, block_stress, &bars, depth)
    };

    let convergence = Convergence {
        initial_depth_m: [lower, upper],
        iterations: 0,
        max_iterations: MAX_ITERATIONS,
        relative_tolerance: FORCE_TOLERANCE,
    };
    let upper_state = evaluate(upper);
    if upper_state.relative_residual() <= FORCE_TOLERANCE {
        return upper_state.finish(face_y, inward, upper, &bars, block_stress, convergence);
    }
    if upper_state.residual < 0.0 {
        return Err(EquilibriumError::NoBracket);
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
                mid,
                &bars,
                block_stress,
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
    elastic_modulus: f64,
    yield_strength: f64,
}

impl BarAtDepth {
    fn new(bar: &SteelBar, face_y: f64, inward: f64) -> Self {
        assert!(
            matches!(bar.bar.material, ReinforcementMaterial::Steel {}),
            "SteelBar requires steel reinforcement"
        );
        assert!(
            bar.bar.xy.iter().all(|v| v.is_finite()),
            "bar coordinates must be finite"
        );
        let diameter = bar.bar.diameter;
        assert!(
            diameter.is_finite() && diameter > 0.0,
            "bar diameter must be finite and positive"
        );
        assert!(
            bar.elastic_modulus.is_finite() && bar.elastic_modulus >= 0.0,
            "steel modulus must be finite and nonnegative"
        );
        assert!(
            bar.yield_strength.is_finite() && bar.yield_strength >= 0.0,
            "steel yield strength must be finite and nonnegative"
        );
        Self {
            depth: inward * (bar.bar.xy[1] - face_y),
            area: PI * (diameter / 2.0).powi(2),
            elastic_modulus: bar.elastic_modulus,
            yield_strength: bar.yield_strength,
        }
    }

    fn force_at_zero_depth(&self) -> f64 {
        if self.elastic_modulus == 0.0 {
            return 0.0;
        }
        let stress = if self.depth == 0.0 {
            (ULTIMATE_STRAIN * self.elastic_modulus).min(self.yield_strength)
        } else {
            -self.yield_strength.copysign(self.depth)
        };
        stress * self.area
    }

    fn at_depth(&self, depth: f64) -> BarResult {
        let strain = ULTIMATE_STRAIN * (1.0 - self.depth / depth);
        let trial = if self.elastic_modulus == 0.0 {
            0.0
        } else {
            self.elastic_modulus * strain
        };
        let stress = trial.clamp(-self.yield_strength, self.yield_strength);
        BarResult {
            strain,
            stress,
            force: stress * self.area,
            yielded: self.yield_strength > 0.0 && trial.abs() >= self.yield_strength,
        }
    }
}

struct ForceState {
    moments: AreaMoments,
    concrete_force: f64,
    residual: f64,
    total_absolute_force: f64,
}

impl ForceState {
    fn at_depth(moments: AreaMoments, block_stress: f64, bars: &[BarAtDepth], depth: f64) -> Self {
        let concrete_force = block_stress * moments.area;
        let mut residual = concrete_force;
        let mut total_absolute_force = concrete_force;
        for bar in bars {
            let force = bar.at_depth(depth).force;
            residual += force;
            total_absolute_force += force.abs();
        }
        Self {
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
        depth: f64,
        bars: &[BarAtDepth],
        block_stress: f64,
        convergence: Convergence,
    ) -> Result<Equilibrium, EquilibriumError> {
        let Some(mut centroid) = self.moments.centroid() else {
            return Err(EquilibriumError::DidNotConverge);
        };
        centroid[1] += face_y;
        let results: Vec<_> = bars.iter().map(|bar| bar.at_depth(depth)).collect();
        // Sum moments about the compression fibre. first_moment[1] is already
        // relative to this ordinate. Moving the origin leaves the moment
        // invariant at exact force equilibrium.
        let mut moment = block_stress * self.moments.first_moment[1];
        for (bar, result) in bars.iter().zip(&results) {
            moment += result.force * inward * bar.depth;
        }
        Ok(Equilibrium {
            convergence,
            compression_y: face_y,
            neutral_axis_depth: depth,
            moment,
            concrete: ConcreteResult {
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
