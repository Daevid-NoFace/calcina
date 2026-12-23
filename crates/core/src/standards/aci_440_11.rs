//! ACI CODE-440.11-22 (SI), nominal flexural and one-way shear strength.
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

/// Modulus [Pa] for normalweight concrete of cylinder strength [MPa], §19.2.2.1(b).
pub fn concrete_modulus(strength_mpa: f64) -> f64 {
    4700.0 * strength_mpa.sqrt() * 1e6
}

/// Transverse reinforcement strain limit [–], §20.2.2.6.
pub const TRANSVERSE_STRAIN_LIMIT: f64 = 0.005;

/// Maximum GFRP transverse stress [Pa] for design bend strength and modulus [Pa],
/// §20.2.2.6. Both properties must refer to the same temperature.
pub fn transverse_stress(bend_strength: f64, modulus: f64) -> f64 {
    bend_strength.min(TRANSVERSE_STRAIN_LIMIT * modulus)
}

/// Minimum A_fv f_ft per unit web area b_w s [Pa] for cylinder strength [MPa],
/// §9.6.3.4(a,b), neglecting torsion. This form also works at zero leg strength.
pub fn minimum_transverse_stress(strength_mpa: f64) -> f64 {
    (0.062 * strength_mpa.sqrt()).max(0.35) * 1e6
}

/// Size effect factor [–] for effective depth [m], Table 22.5.5.1.3.
pub fn size_factor(depth: f64, meets_minimum: bool) -> f64 {
    if meets_minimum {
        1.0
    } else {
        (2.0 / (1.0 + 0.004 * depth * 1000.0)).sqrt().min(1.0)
    }
}

/// Concrete shear stress [Pa] at zero axial load, §22.5.3.1 and Table 22.5.5.1.
/// Inputs are cylinder strength [MPa], cracked depth ratio and size factor [–].
pub fn concrete_shear_stress(strength_mpa: f64, k_cr: f64, lambda_s: f64) -> f64 {
    (0.42 * k_cr).max(0.066) * lambda_s * strength_mpa.sqrt().min(8.3) * 1e6
}

/// Upper bound on nominal web shear stress [Pa] for cylinder strength [MPa],
/// §22.5.1.2, before application of the strength reduction factor.
pub fn web_limit_stress(strength_mpa: f64) -> f64 {
    0.2 * strength_mpa * 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_shear_limits() {
        assert!((concrete_modulus(25.0) - 23.5e9).abs() < 1e-5);
        assert!((minimum_transverse_stress(25.0) - 350_000.0).abs() < 1e-8);
        assert!((minimum_transverse_stress(36.0) - 372_000.0).abs() < 1e-8);
        assert!((size_factor(0.25, false) - 1.0).abs() < 1e-14);
        assert!((size_factor(0.75, true) - 1.0).abs() < 1e-14);
        assert!((size_factor(0.75, false) - 0.5_f64.sqrt()).abs() < 1e-14);
        assert!((concrete_shear_stress(25.0, 0.1, 1.0) - 330_000.0).abs() < 1e-8);
        assert!((concrete_shear_stress(36.0, 0.2, 1.0) - 504_000.0).abs() < 1e-8);
        assert!((web_limit_stress(30.0) - 6e6).abs() < 1e-8);
    }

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
