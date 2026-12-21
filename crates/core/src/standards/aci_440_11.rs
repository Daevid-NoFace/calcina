//! ACI CODE-440.11-22, Chapter 22 (SI), nominal flexural strength.
//! Fire factors, thermal reduction and mixed reinforcement are Calcina choices.

/// Maximum concrete compression strain [–], §22.2.2.1.
pub const ULTIMATE_STRAIN: f64 = 0.003;

/// Uniform stress divided by cylinder strength [–], §22.2.2.4.1.
pub const WHITNEY_FACTOR: f64 = 0.85;

/// Whitney depth ratio β₁ [–] for cylinder strength [MPa], Table 22.2.2.4.3.
/// Restricted to the intersection of the SI table and Calcina's material range.
pub fn beta_one(strength_mpa: f64) -> Option<f64> {
    if !(21.0..=50.0).contains(&strength_mpa) {
        return None;
    }
    Some(0.85 - 0.05 * (strength_mpa - 28.0).max(0.0) / 7.0)
}

/// Balanced neutral axis depth [m] for a single GFRP layer at depth [m]
/// with tensile strain limit [–], commentary Eq. R22.3.1.1b.
pub fn balanced_depth(depth: f64, rupture_strain: f64) -> f64 {
    depth * ULTIMATE_STRAIN / (ULTIMATE_STRAIN + rupture_strain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_table_in_the_supported_strength_range() {
        for (strength, expected) in [
            (21.0, 0.85),
            (28.0, 0.85),
            (35.0, 0.80),
            (42.0, 0.75),
            (50.0, 0.6928571428571428),
        ] {
            assert!((beta_one(strength).unwrap() - expected).abs() < 1e-14);
        }
        for strength in [20.0, 20.999, 50.001, f64::NAN] {
            assert_eq!(beta_one(strength), None);
        }
    }
}
