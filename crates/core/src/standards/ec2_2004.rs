//! EN 1992-1-2:2004 thermal properties of normal-weight concrete.
//!
//! Siliceous and calcareous aggregates share one curve for specific heat.
//! Outside 20..=1200 °C the temperature is clamped, so the end values hold.
//!
//! - Specific heat: §3.3.2, §3.3.2(1) outside 100..=200 °C, moisture branch §3.3.2(2) inside.
//! - Density: §3.3.2, loss of mass with temperature.
//! - Conductivity: §3.3.3, **lower limit**. The National Annex chooses within
//!   the lower and upper limits; Annex A is compatible with the lower limit,
//!   and Pyrosec uses it by default.

use crate::material::Thermal;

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
