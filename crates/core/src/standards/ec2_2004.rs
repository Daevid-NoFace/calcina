//! EN 1992-1-2:2004 material properties of normal-weight concrete and reinforcing steel.
//!
//! Siliceous and calcareous aggregates share one curve for specific heat.
//! Outside 20..=1200 °C the temperature is clamped, so the end values hold.
//!
//! - Specific heat: §3.3.2, §3.3.2(1) outside 100..=200 °C, moisture branch §3.3.2(2) inside.
//! - Density: §3.3.2, loss of mass with temperature.
//! - Conductivity: §3.3.3, **lower limit**. The National Annex chooses within
//!   the lower and upper limits; Annex A is compatible with the lower limit,
//!   and Calcina uses it by default.

use crate::material::Thermal;
use serde::{Deserialize, Serialize};

/// Lower end of the validity range of the standard [°C].
const T_MIN: f64 = 20.0;
/// Upper end of the validity range of the standard [°C].
const T_MAX: f64 = 1200.0;
/// Moisture peak of the specific heat for u = 1.5 % [J/(kg·K)] (§3.3.2).
const CP_PEAK_1_5: f64 = 1470.0;
/// Moisture peak of the specific heat for u = 3 % [J/(kg·K)] (§3.3.2).
const CP_PEAK_3: f64 = 2020.0;
/// Dry specific heat at 20..=100 °C [J/(kg·K)].
const CP_DRY_20: f64 = 900.0;

/// Temperature grid shared by Tables 3.1 and 3.2a [°C].
const TABLE_T: [f64; 13] = [
    T_MIN, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0, T_MAX,
];

/// Aggregate type for normal-weight concrete (Table 3.1).
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aggregate {
    /// Siliceous aggregate (column 2).
    #[default]
    Siliceous,
    /// Calcareous aggregate (column 5).
    Calcareous,
}

/// Manufacturing process of Class N reinforcing steel (Table 3.2a).
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SteelType {
    /// Hot-rolled reinforcing steel.
    #[default]
    HotRolled,
    /// Cold-worked reinforcing steel.
    ColdWorked,
}

/// Strength reduction curve for Class N reinforcing steel (Figure 4.2a).
pub enum SteelStrengthCurve {
    /// Curve 1 or 2, for tension reinforcement at a strain of at least 2%.
    Tension(SteelType),
    /// Curve 3, for compression reinforcement and tension at a strain below 2%.
    ProofStress,
}

/// Concrete compressive strength factor k_c = f_c,θ / f_ck [–] at temperature `t` [°C].
///
/// EN 1992-1-2:2004 §4.2.4.2(1), Table 3.1 columns 2 and 5.
pub fn k_c(t: f64, aggregate: Aggregate) -> f64 {
    k_c_interpolation(t, aggregate).value
}

/// Table interval and concrete strength factor at temperature `t` [°C].
pub(crate) fn k_c_interpolation(t: f64, aggregate: Aggregate) -> Interpolation {
    let values = match aggregate {
        Aggregate::Siliceous => [
            1.0, 1.0, 0.95, 0.85, 0.75, 0.60, 0.45, 0.30, 0.15, 0.08, 0.04, 0.01, 0.0,
        ],
        Aggregate::Calcareous => [
            1.0, 1.0, 0.97, 0.91, 0.85, 0.74, 0.60, 0.43, 0.27, 0.15, 0.06, 0.02, 0.0,
        ],
    };
    interpolate(t, &TABLE_T, &values)
}

/// Reinforcing steel strength factor k_s [–] at temperature `t` [°C].
///
/// EN 1992-1-2:2004 §4.2.4.3(1), Table 3.2a columns 2 and 3 and Figure 4.2a.
pub fn k_s(t: f64, curve: SteelStrengthCurve) -> f64 {
    k_s_interpolation(t, curve).value
}

/// Table interval and steel strength factor at temperature `t` [°C].
pub(crate) fn k_s_interpolation(t: f64, curve: SteelStrengthCurve) -> Interpolation {
    let values = match curve {
        SteelStrengthCurve::Tension(SteelType::HotRolled) => [
            1.0, 1.0, 1.0, 1.0, 1.0, 0.78, 0.47, 0.23, 0.11, 0.06, 0.04, 0.02, 0.0,
        ],
        SteelStrengthCurve::Tension(SteelType::ColdWorked) => [
            1.0, 1.0, 1.0, 1.0, 0.94, 0.67, 0.40, 0.12, 0.11, 0.08, 0.05, 0.03, 0.0,
        ],
        SteelStrengthCurve::ProofStress => {
            return interpolate(
                t,
                &[T_MIN, 100.0, 400.0, 500.0, 700.0, T_MAX],
                &[1.0, 1.0, 0.70, 0.57, 0.10, 0.0],
            );
        }
    };
    interpolate(t, &TABLE_T, &values)
}

/// Reinforcing steel modulus factor k_Es = E_s,θ / E_s [–] at temperature `t` [°C].
///
/// EN 1992-1-2:2004 §3.2.3, Table 3.2a (including the July 2008 corrigendum),
/// columns 6 and 7.
pub fn k_es(t: f64, steel: SteelType) -> f64 {
    k_es_interpolation(t, steel).value
}

/// Table interval and steel modulus factor at temperature `t` [°C].
pub(crate) fn k_es_interpolation(t: f64, steel: SteelType) -> Interpolation {
    let values = match steel {
        SteelType::HotRolled => [
            1.0, 1.0, 0.90, 0.80, 0.70, 0.60, 0.31, 0.13, 0.09, 0.07, 0.04, 0.02, 0.0,
        ],
        SteelType::ColdWorked => [
            1.0, 1.0, 0.87, 0.72, 0.56, 0.40, 0.24, 0.08, 0.06, 0.05, 0.03, 0.02, 0.0,
        ],
    };
    interpolate(t, &TABLE_T, &values)
}

/// Material factor and the table interval used to evaluate it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Interpolation {
    /// Temperature before clamping [°C].
    pub temperature_c: f64,
    /// Temperature within the tabulated range [°C].
    pub evaluated_c: f64,
    /// Lower and upper table temperatures [°C].
    pub temperatures_c: [f64; 2],
    /// Corresponding tabulated factors [–].
    pub factors: [f64; 2],
    /// Resulting factor [–].
    pub value: f64,
}

/// Preserve the original endpoint value without interpolating past the last row.
fn interpolate<const N: usize>(
    t: f64,
    temperatures: &[f64; N],
    factors: &[f64; N],
) -> Interpolation {
    assert!(t.is_finite(), "temperature must be finite, got {t}");
    let evaluated_c = t.clamp(T_MIN, T_MAX);
    let upper = temperatures
        .partition_point(|&temperature| temperature <= evaluated_c)
        .min(N - 1);
    let lower = upper - 1;
    let value = if evaluated_c == T_MAX {
        factors[upper]
    } else {
        let fraction =
            (evaluated_c - temperatures[lower]) / (temperatures[upper] - temperatures[lower]);
        factors[lower] + fraction * (factors[upper] - factors[lower])
    };
    Interpolation {
        temperature_c: t,
        evaluated_c,
        temperatures_c: [temperatures[lower], temperatures[upper]],
        factors: [factors[lower], factors[upper]],
        value,
    }
}

/// Normal-weight concrete (siliceous or calcareous) per EN 1992-1-2:2004.
pub struct Ec2Concrete {
    /// Moisture content by weight u [%], in 0..=3
    pub moisture: f64,
    /// Density at 20 °C [kg/m³]
    pub rho_20: f64,
}

impl Ec2Concrete {
    /// Peak of the specific heat around 100..=115 °C [J/(kg·K)], linear in `moisture`
    /// between the tabulated values at u = 0, 1.5 and 3 %.
    fn cp_peak(&self) -> f64 {
        let u = self.moisture;
        if u <= 1.5 {
            CP_DRY_20 + (CP_PEAK_1_5 - CP_DRY_20) * u / 1.5
        } else {
            CP_PEAK_1_5 + (CP_PEAK_3 - CP_PEAK_1_5) * (u - 1.5) / 1.5
        }
    }
}

/// Dry specific heat [J/(kg·K)] at `t` [°C] (already clamped), §3.3.2.
fn cp_dry(t: f64) -> f64 {
    if t <= 100.0 {
        900.0
    } else if t <= 200.0 {
        900.0 + (t - 100.0)
    } else if t <= 400.0 {
        1000.0 + (t - 200.0) / 2.0
    } else {
        1100.0
    }
}

impl Thermal for Ec2Concrete {
    fn k(&self, t: f64) -> f64 {
        let x = t.clamp(T_MIN, T_MAX) / 100.0;
        1.36 - 0.136 * x + 0.0057 * x * x
    }

    fn rho(&self, t: f64) -> f64 {
        assert!(
            self.rho_20.is_finite() && self.rho_20 > 0.0,
            "rho_20 must be finite and positive, got {}",
            self.rho_20
        );
        let t = t.clamp(T_MIN, T_MAX);
        let f = if t <= 115.0 {
            1.0
        } else if t <= 200.0 {
            1.0 - 0.02 * (t - 115.0) / 85.0
        } else if t <= 400.0 {
            0.98 - 0.03 * (t - 200.0) / 200.0
        } else {
            0.95 - 0.07 * (t - 400.0) / 800.0
        };
        self.rho_20 * f
    }

    fn cp_spent(&self, t: f64) -> f64 {
        // Use the same §3.3.2(2) baseline as first heating at zero moisture.
        Self {
            moisture: 0.0,
            ..*self
        }
        .cp(t)
    }

    fn cp(&self, t: f64) -> f64 {
        assert!(
            (0.0..=3.0).contains(&self.moisture),
            "moisture must be in 0..=3 %, got {}",
            self.moisture
        );
        let t = t.clamp(T_MIN, T_MAX);
        // §3.3.2(2) applies to every moisture value, u = 0 included: the table gives
        // cp_peak = 900 there, which keeps cp continuous in u. It differs from the
        // dry curve of §3.3.2(1) by at most 15 J/(kg·K) between 100 and 200 °C.
        if t <= 100.0 || t > 200.0 {
            return cp_dry(t);
        }
        let peak = self.cp_peak();
        if t <= 115.0 {
            peak
        } else {
            peak + (1000.0 - peak) * (t - 115.0) / 85.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RHO: f64 = 2300.0;
    const EPS: f64 = 1e-9;

    fn conc(u: f64) -> Ec2Concrete {
        Ec2Concrete {
            moisture: u,
            rho_20: RHO,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn trace_intervals_follow_each_grid_and_hold_endpoints() {
        let proof = k_s_interpolation(600.0, SteelStrengthCurve::ProofStress);
        assert_eq!(proof.temperatures_c, [500.0, 700.0]);
        assert_eq!(proof.factors, [0.57, 0.10]);
        assert!(close(proof.value, 0.335));
        let cold = k_es_interpolation(-5.0, SteelType::ColdWorked);
        assert_eq!(cold.temperature_c, -5.0);
        assert_eq!(cold.evaluated_c, 20.0);
        assert_eq!(cold.value, 1.0);
        let hot = k_c_interpolation(1300.0, Aggregate::Siliceous);
        assert_eq!(hot.temperatures_c, [1100.0, 1200.0]);
        assert_eq!(hot.evaluated_c, 1200.0);
        assert_eq!(hot.value, 0.0);
    }

    #[test]
    fn concrete_strength_factors_match_ec2() {
        // Table 3.1 columns 2 and 5, plus range checks.
        for (t, siliceous, calcareous) in [
            (0.0, 1.0, 1.0),
            (20.0, 1.0, 1.0),
            (100.0, 1.0, 1.0),
            (200.0, 0.95, 0.97),
            (300.0, 0.85, 0.91),
            (400.0, 0.75, 0.85),
            (500.0, 0.60, 0.74),
            (600.0, 0.45, 0.60),
            (700.0, 0.30, 0.43),
            (800.0, 0.15, 0.27),
            (900.0, 0.08, 0.15),
            (1000.0, 0.04, 0.06),
            (1100.0, 0.01, 0.02),
            (1200.0, 0.0, 0.0),
            (1500.0, 0.0, 0.0),
        ] {
            let actual = (k_c(t, Aggregate::Siliceous), k_c(t, Aggregate::Calcareous));
            assert_eq!(actual, (siliceous, calcareous), "Table 3.1 at {t} °C");
        }
        assert!(close(k_c(550.0, Aggregate::Siliceous), 0.525));
        assert!(close(k_c(550.0, Aggregate::Calcareous), 0.67));
    }

    fn steel_factors(t: f64) -> (f64, f64, f64, f64) {
        (
            k_s(t, SteelStrengthCurve::Tension(SteelType::HotRolled)),
            k_s(t, SteelStrengthCurve::Tension(SteelType::ColdWorked)),
            k_es(t, SteelType::HotRolled),
            k_es(t, SteelType::ColdWorked),
        )
    }

    #[test]
    fn class_n_tension_strength_and_modulus_match_ec2() {
        // Table 3.2a columns 2, 3, 6 and 7 (including the July 2008 corrigendum).
        for (t, ks_hot, ks_cold, kes_hot, kes_cold) in [
            (0.0, 1.0, 1.0, 1.0, 1.0),
            (20.0, 1.0, 1.0, 1.0, 1.0),
            (100.0, 1.0, 1.0, 1.0, 1.0),
            (200.0, 1.0, 1.0, 0.90, 0.87),
            (300.0, 1.0, 1.0, 0.80, 0.72),
            (400.0, 1.0, 0.94, 0.70, 0.56),
            (500.0, 0.78, 0.67, 0.60, 0.40),
            (600.0, 0.47, 0.40, 0.31, 0.24),
            (700.0, 0.23, 0.12, 0.13, 0.08),
            (800.0, 0.11, 0.11, 0.09, 0.06),
            (900.0, 0.06, 0.08, 0.07, 0.05),
            (1000.0, 0.04, 0.05, 0.04, 0.03),
            (1100.0, 0.02, 0.03, 0.02, 0.02),
            (1200.0, 0.0, 0.0, 0.0, 0.0),
            (1500.0, 0.0, 0.0, 0.0, 0.0),
        ] {
            assert_eq!(
                steel_factors(t),
                (ks_hot, ks_cold, kes_hot, kes_cold),
                "Table 3.2a at {t} °C"
            );
        }
        let (ks_hot, ks_cold, kes_hot, kes_cold) = steel_factors(550.0);
        assert!(close(ks_hot, 0.625));
        assert!(close(ks_cold, 0.535));
        assert!(close(kes_hot, 0.455));
        assert!(close(kes_cold, 0.32));
    }

    #[test]
    fn class_n_proof_stress_matches_ec2_curve_three() {
        // §4.2.4.3(1), exact breakpoints followed by interior values in all five segments.
        for (t, expected) in [
            (0.0, 1.0),
            (20.0, 1.0),
            (100.0, 1.0),
            (400.0, 0.70),
            (500.0, 0.57),
            (700.0, 0.10),
            (1200.0, 0.0),
            (1500.0, 0.0),
        ] {
            assert_eq!(k_s(t, SteelStrengthCurve::ProofStress), expected, "{t} °C");
        }
        for (t, expected) in [
            (60.0, 1.0),
            (250.0, 0.85),
            (450.0, 0.635),
            (600.0, 0.335),
            (950.0, 0.05),
        ] {
            assert!(
                close(k_s(t, SteelStrengthCurve::ProofStress), expected),
                "{t} °C"
            );
        }
    }

    #[test]
    #[should_panic(expected = "temperature must be finite")]
    fn mechanical_factors_reject_nan_temperature() {
        k_c(f64::NAN, Aggregate::Siliceous);
    }

    #[test]
    fn values_at_breakpoints() {
        // (theta, cp u=0, cp u=1.5, cp u=3)
        let cp = [
            (20.0, 900.0, 900.0, 900.0),
            (100.0, 900.0, 900.0, 900.0),
            (115.0, 900.0, 1470.0, 2020.0),
            (200.0, 1000.0, 1000.0, 1000.0),
            (400.0, 1100.0, 1100.0, 1100.0),
            (1200.0, 1100.0, 1100.0, 1100.0),
        ];
        for (t, c0, c15, c3) in cp {
            assert!(close(conc(0.0).cp(t), c0), "cp u=0 at {t}");
            assert!(close(conc(1.5).cp(t), c15), "cp u=1.5 at {t}");
            assert!(close(conc(3.0).cp(t), c3), "cp u=3 at {t}");
        }
        // u = 0 uses the moisture branch too: line from (115, 900) to (200, 1000).
        assert!(close(conc(0.0).cp(150.0), 900.0 + 100.0 * 35.0 / 85.0));
        // Just above 100 °C the peak applies.
        assert!(close(conc(1.5).cp(101.0), 1470.0));
        // Midway of the linear decrease: 115..200 -> t = 157.5.
        assert!(close(conc(3.0).cp(157.5), 1510.0));
        // theta, rho for rho_20 = 2300
        let rho = [
            (20.0, 2300.0),
            (115.0, 2300.0),
            (200.0, 2254.0),
            (400.0, 2185.0),
            (1200.0, 2024.0),
        ];
        for (t, r) in rho {
            assert!(close(conc(1.5).rho(t), r), "rho at {t}");
        }
        let k = [
            (20.0, 1.333028),
            (100.0, 1.2297),
            (115.0, 1.21113825),
            (200.0, 1.1108),
            (400.0, 0.9072),
            (1200.0, 0.5488),
        ];
        for (t, v) in k {
            assert!(close(conc(1.5).k(t), v), "k at {t}");
        }
    }

    #[test]
    fn continuous_where_standard_is() {
        for u in [0.0, 1.5, 3.0] {
            let c = conc(u);
            for t in [115.0, 200.0, 400.0] {
                assert!(
                    (c.cp(t - 1e-9) - c.cp(t + 1e-9)).abs() < 1e-6,
                    "cp u={u} at {t}"
                );
            }
        }
        let c = conc(1.5);
        for t in [100.0, 115.0, 200.0, 400.0, 1200.0] {
            let (lo, hi) = (t - 1e-9, t + 1e-9);
            assert!((c.rho(lo) - c.rho(hi)).abs() < 1e-6, "rho at {t}");
            assert!((c.k(lo) - c.k(hi)).abs() < EPS, "k at {t}");
        }
    }

    #[test]
    fn cp_jumps_at_100() {
        for (u, peak) in [(0.0, 900.0), (1.5, 1470.0), (3.0, 2020.0)] {
            let c = conc(u);
            let jump = c.cp(100.0 + 1e-9) - c.cp(100.0);
            assert!((jump - (peak - 900.0)).abs() < 1e-6, "u={u}: jump {jump}");
        }
    }

    #[test]
    fn cp_continuous_in_moisture() {
        for t in [110.0, 150.0] {
            let d = (conc(0.0).cp(t) - conc(1e-9).cp(t)).abs();
            assert!(d < 1e-4, "cp at {t}: {d}");
        }
    }

    #[test]
    fn clamped_outside_range() {
        let c = conc(1.5);
        assert_eq!(c.cp(0.0), c.cp(20.0));
        assert_eq!(c.rho(0.0), c.rho(20.0));
        assert_eq!(c.k(0.0), c.k(20.0));
        assert_eq!(c.cp(1500.0), c.cp(1200.0));
        assert_eq!(c.rho(1500.0), c.rho(1200.0));
        assert_eq!(c.k(1500.0), c.k(1200.0));
    }

    #[test]
    fn moisture_interpolates() {
        assert!(close(conc(0.75).cp(110.0), 1185.0));
        assert!(close(conc(2.25).cp(110.0), 1745.0));
    }

    #[test]
    #[should_panic(expected = "moisture")]
    fn negative_moisture_panics() {
        conc(-0.1).cp(110.0);
    }

    #[test]
    #[should_panic(expected = "moisture")]
    fn excess_moisture_panics() {
        conc(3.1).cp(110.0);
    }

    #[test]
    #[should_panic(expected = "rho_20")]
    fn non_positive_density_panics() {
        let c = Ec2Concrete {
            moisture: 1.5,
            rho_20: 0.0,
        };
        c.rho(20.0);
    }
}
