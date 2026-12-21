//! Hot tensile properties of glass fibre reinforced polymer (GFRP) bars.
//!
//! Bisby (Queen's thesis, 2003, catalogued in 2005) as reproduced by
//! Firmo (2015), Eq. 2.5 and Table 2.2, and Wafa (2022), Eq. 2-21 and Table 2-2.
//! Saafi (2002), doi:10.1016/S0263-8223(02)00045-4, p. 14, Eqs. 4–5,
//! with the cold endpoint of Martínez González (2021), Tables 4–5.
//! See `docs/validation/frp/README.md` for the source checks and conventions.
//!
//! Both models hold the cold properties through 20 °C. Bisby's fitted
//! tails remain positive. Saafi loses both properties at 400 °C.

use serde::{Deserialize, Serialize};

/// Reference temperature for the input bar properties [°C].
const COLD: f64 = 20.0;

/// Temperature reduction model for GFRP bars.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrpModel {
    /// Sigmoid fits normalized separately at 20 °C.
    #[default]
    Bisby,
    /// Piecewise linear law with the SCBEAM thesis cold endpoint.
    Saafi,
}

/// Tensile strength factor k_f [–] at bar temperature `t` [°C].
pub fn k_f(t: f64, model: FrpModel) -> f64 {
    let t = bar_temperature(t);
    match model {
        FrpModel::Bisby => STRENGTH.normalized(t),
        // Thesis Table 4 deliberately jumps from 1 to about 0.95 above 20 °C.
        FrpModel::Saafi if t <= COLD => 1.0,
        FrpModel::Saafi => saafi_strength(t),
    }
}

/// Tensile elastic modulus factor k_E [–] at bar temperature `t` [°C].
pub fn k_e(t: f64, model: FrpModel) -> f64 {
    let t = bar_temperature(t);
    match model {
        FrpModel::Bisby => MODULUS.normalized(t),
        FrpModel::Saafi if t <= 100.0 => 1.0,
        FrpModel::Saafi if t <= 300.0 => 1.25 - 0.0025 * t,
        FrpModel::Saafi if t < 400.0 => 2.0 - 0.005 * t,
        FrpModel::Saafi => 0.0,
    }
}

fn bar_temperature(t: f64) -> f64 {
    assert!(t.is_finite(), "temperature must be finite, got {t}");
    t.max(COLD)
}

/// Original Saafi strength factor [–] at temperature `t` [°C] before the thesis override.
fn saafi_strength(t: f64) -> f64 {
    (1.0 - 0.0025 * t).max(0.0)
}

struct BisbyFit {
    /// Lower asymptote [–].
    a: f64,
    /// Rate coefficient [1/°C], including the table's 10⁻³ multiplier.
    b: f64,
    /// Inflection temperature [°C].
    c: f64,
}

const STRENGTH: BisbyFit = BisbyFit {
    a: 0.10,
    b: 0.00810,
    c: 289.14,
};
const MODULUS: BisbyFit = BisbyFit {
    a: 0.05,
    b: 0.00791,
    c: 320.35,
};

impl BisbyFit {
    fn raw(&self, t: f64) -> f64 {
        0.5 * (1.0 + self.a) - 0.5 * (1.0 - self.a) * (self.b * (t - self.c)).tanh()
    }

    fn normalized(&self, t: f64) -> f64 {
        self.raw(t) / self.raw(COLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-14, "{actual} vs {expected}");
    }

    #[test]
    fn bisby_matches_published_fits_before_normalization() {
        // Independent decimal evaluation of a + (1 − a)/(1 + exp(2b(T − c))).
        check(STRENGTH.raw(20.0), 0.988645317790965);
        check(MODULUS.raw(20.0), 0.991863796470194);
        check(STRENGTH.raw(289.14), 0.55);
        check(MODULUS.raw(320.35), 0.525);
        check(STRENGTH.raw(400.0), 0.228112283528915);
        check(MODULUS.raw(400.0), 0.259914894946083);
    }

    #[test]
    fn default_is_bisby_with_each_property_relative_to_its_cold_value() {
        let model = FrpModel::default();
        assert_eq!(model, FrpModel::Bisby);
        for (t, strength, modulus) in [
            (100.0, 0.970871345716714, 0.979742107253282),
            (289.14, 0.556316800476963, 0.645187599476742),
            (320.35, 0.443639966394671, 0.529306545786175),
            (400.0, 0.230732174040545, 0.262046962366262),
            (1200.0, 0.101148864630465, 0.050411013385069),
        ] {
            check(k_f(t, model), strength);
            check(k_e(t, model), modulus);
        }
    }

    #[test]
    fn saafi_matches_thesis_tables_four_and_five_including_the_cold_jump() {
        check(saafi_strength(0.0), 1.0);
        check(saafi_strength(20.0), 0.95);
        for (t, strength, modulus) in [
            (20.0, 1.0, 1.0),
            (20.0_f64.next_up(), 0.95, 1.0),
            (100.0, 0.75, 1.0),
            (200.0, 0.50, 0.75),
            (300.0, 0.25, 0.50),
            (350.0, 0.125, 0.25),
            (400.0, 0.0, 0.0),
            (1200.0, 0.0, 0.0),
        ] {
            check(k_f(t, FrpModel::Saafi), strength);
            check(k_e(t, FrpModel::Saafi), modulus);
        }
    }

    #[test]
    fn factors_hold_cold_properties_then_decrease_with_heating() {
        for model in [FrpModel::Bisby, FrpModel::Saafi] {
            for factor in [k_f, k_e] {
                for t in [-10.0, 0.0, COLD] {
                    assert_eq!(factor(t, model), 1.0);
                }
                let mut previous = 1.0;
                for t in 21..=1260 {
                    let value = factor(f64::from(t), model);
                    assert!((0.0..=previous).contains(&value), "{model:?} at {t} °C");
                    previous = value;
                }
            }
        }
    }

    #[test]
    #[should_panic(expected = "temperature must be finite")]
    fn strength_rejects_nan_before_clamping() {
        k_f(f64::NAN, FrpModel::Bisby);
    }

    #[test]
    #[should_panic(expected = "temperature must be finite")]
    fn modulus_rejects_infinity() {
        k_e(f64::INFINITY, FrpModel::Saafi);
    }
}
