//! Fire gas temperature curves.
//!
//! Time is in seconds [s], temperatures in °C.

/// Gas temperature as a function of time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gas {
    /// Standard ISO 834 / EN 1991-1-2 nominal curve
    Iso834,
    /// ASTM E119 standard furnace curve
    AstmE119,
    /// Constant gas temperature [°C]
    Constant(f64),
    /// EN 1991-1-2 Annex A parametric fire, with cooling
    Parametric(Parametric),
}

impl Gas {
    /// Gas temperature [°C] at time `t` [s].
    ///
    /// ISO 834 follows EN 1991-1-2 §3.2.1 eq. (3.4):
    /// θg = 20 + 345·log10(8·t + 1), with t in **minutes**.
    /// Here `t` is in seconds, so the code uses t_min = t / 60.
    ///
    /// ASTM E119 uses linear interpolation of Table X1.1 and holds the
    /// eight-hour temperature thereafter (§7.1.1.1). Time must be finite and nonnegative.
    ///
    /// The parametric fire follows EN 1991-1-2 Annex A: heating (A.1) up to the peak,
    /// then linear cooling (A.11) down to 20 °C.
    pub fn temperature(&self, t: f64) -> f64 {
        match *self {
            Gas::Iso834 => 20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10(),
            Gas::AstmE119 => astm_e119(t),
            Gas::Constant(temp) => temp,
            Gas::Parametric(fire) => fire.temperature(t),
        }
    }
}

/// Fire growth rate, EN 1991-1-2 Annex A, A(10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthRate {
    /// Slow fire growth, t_lim = 25 min
    Slow,
    /// Medium fire growth, t_lim = 20 min
    Medium,
    /// Fast fire growth, t_lim = 15 min
    Fast,
}

impl GrowthRate {
    /// Shortest possible time to the peak, t_lim [h].
    fn t_lim(self) -> f64 {
        match self {
            Self::Slow => 25.0 / 60.0,
            Self::Medium => 20.0 / 60.0,
            Self::Fast => 15.0 / 60.0,
        }
    }
}

/// Why a [`Parametric`] fire could not be built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParametricError {
    /// Opening factor outside 0.02..=0.20 m^½
    OpeningFactor,
    /// Thermal inertia outside 100..=2200 J/(m²·s^½·K)
    ThermalInertia,
    /// Design fire load density outside 50..=1000 MJ/m²
    FireLoad,
    /// The factor k of (A.10) is not positive, so Annex A gives no heating curve
    Correction,
}

impl std::fmt::Display for ParametricError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OpeningFactor => {
                write!(f, "the opening factor must be between 0.02 and 0.20 m^½")
            }
            Self::ThermalInertia => write!(
                f,
                "the thermal inertia b must be between 100 and 2200 J/(m²·s^½·K)"
            ),
            Self::FireLoad => {
                write!(f, "the fire load density must be between 50 and 1000 MJ/m²")
            }
            Self::Correction => write!(
                f,
                "the factor k of (A.10) is not positive, so Annex A gives no heating curve"
            ),
        }
    }
}

impl std::error::Error for ParametricError {}

/// EN 1991-1-2 Annex A parametric fire.
///
/// Holds only what the curve needs at each time step, computed once by [`Parametric::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parametric {
    /// Time expansion factor of the heating phase [-]: Γ, or k·Γ_lim if fuel controlled
    gamma_heating: f64,
    /// Time of the peak [h]
    t_peak: f64,
    /// Peak gas temperature [°C]
    theta_max: f64,
    /// Cooling rate in real time [°C/h]
    cooling_rate: f64,
}

/// Intermediate values for the EN 1991-1-2 Annex A report.
/// Kept out of the gas curve copied to each exposed edge.
#[derive(serde::Serialize)]
pub(crate) struct AnnexTrace {
    regime: &'static str,
    /// Time expansion factor [–].
    gamma: f64,
    /// Fuel-controlled factor before correction [–].
    gamma_lim: Option<f64>,
    /// Correction multiplier, unity when inactive [–].
    k: f64,
    /// Effective heating factor [–].
    gamma_heating: f64,
    /// Minimum heating time [min].
    t_lim_min: f64,
    /// Ventilation-controlled time [min].
    t_vent_min: f64,
    /// Expanded time for the cooling branch [h].
    t_star_max_h: f64,
    /// Gas peak time [min].
    peak_min: f64,
    /// Peak gas temperature [°C].
    peak_c: f64,
    /// Magnitude of the real-time cooling slope [°C/min].
    cooling_rate_c_per_min: f64,
    /// Time when the gas returns to 20 °C [min].
    cooling_end_min: f64,
    heating_equations: &'static str,
    cooling_equations: &'static str,
}

impl Parametric {
    /// Parametric fire from the opening factor `o` [m^½] (A(3)), the thermal inertia of
    /// the enclosure `b` [J/(m²·s^½·K)] (A(3)), the design fire load density `q_td`
    /// [MJ/m²] related to the total enclosure area (A(7)) and the growth rate (A(10)).
    pub fn new(o: f64, b: f64, q_td: f64, growth: GrowthRate) -> Result<Self, ParametricError> {
        Self::derive(o, b, q_td, growth).map(|(curve, _)| curve)
    }

    /// Compute the curve and its report from the same branch decisions.
    pub(crate) fn derive(
        o: f64,
        b: f64,
        q_td: f64,
        growth: GrowthRate,
    ) -> Result<(Self, AnnexTrace), ParametricError> {
        // `contains` is false for NaN, so these also reject it.
        if !(0.02..=0.20).contains(&o) {
            return Err(ParametricError::OpeningFactor);
        }
        if !(100.0..=2200.0).contains(&b) {
            return Err(ParametricError::ThermalInertia);
        }
        if !(50.0..=1000.0).contains(&q_td) {
            return Err(ParametricError::FireLoad);
        }

        // (A.2a), (A.9)
        let gamma_of = |o: f64| (o / b).powi(2) / (0.04_f64 / 1160.0).powi(2);
        let gamma = gamma_of(o);
        let t_lim = growth.t_lim();
        // (A.7)
        let t_vent = 0.2e-3 * q_td / o;

        // Equality means fuel controlled, but round-off can push t_vent just above t_lim
        // (O = 0.072, q = 90, fast fire) and the curve jumps by hundreds of °C there.
        // Hence the relative tolerance.
        let mut k = 1.0;
        let (gamma_heating, t_peak, gamma_lim) = if t_vent > t_lim * (1.0 + 1e-9) {
            (gamma, t_vent, None)
        } else {
            let o_lim = 0.1e-3 * q_td / t_lim;
            let gamma_lim = gamma_of(o_lim);
            // (A.10)
            if o > 0.04 && q_td < 75.0 && b < 1160.0 {
                k = 1.0 + ((o - 0.04) / 0.04) * ((q_td - 75.0) / 75.0) * ((1160.0 - b) / 1160.0);
                if k <= 0.0 {
                    return Err(ParametricError::Correction);
                }
            }
            (gamma_lim * k, t_lim, Some(gamma_lim))
        };

        // (A.11), (A.12): the slope depends on t*max, computed with Γ in both regimes.
        let t_star_max = t_vent * gamma;
        let (r, cooling_equations) = if t_star_max <= 0.5 {
            (625.0, "A.11a, A.12")
        } else if t_star_max < 2.0 {
            (250.0 * (3.0 - t_star_max), "A.11b, A.12")
        } else {
            (250.0, "A.11c, A.12")
        };

        let curve = Self {
            gamma_heating,
            t_peak,
            theta_max: heating(t_peak * gamma_heating),
            cooling_rate: r * gamma,
        };
        let fuel = gamma_lim.is_some();
        let trace = AnnexTrace {
            regime: if fuel {
                "fuel_controlled"
            } else {
                "ventilation_controlled"
            },
            gamma,
            gamma_lim,
            k,
            gamma_heating,
            t_lim_min: t_lim * 60.0,
            t_vent_min: t_vent * 60.0,
            t_star_max_h: t_star_max,
            peak_min: curve.peak_min(),
            peak_c: curve.theta_max,
            cooling_rate_c_per_min: curve.cooling_rate / 60.0,
            cooling_end_min: 60.0 * (t_peak + (curve.theta_max - 20.0) / curve.cooling_rate),
            heating_equations: if fuel {
                "A.1, A.2b, A.7–A.10"
            } else {
                "A.1, A.2a, A.7"
            },
            cooling_equations,
        };
        Ok((curve, trace))
    }

    /// Analytical time of the gas peak [min].
    pub fn peak_min(self) -> f64 {
        self.t_peak * 60.0
    }

    /// Gas temperature [°C] at time `t` [s].
    fn temperature(&self, t: f64) -> f64 {
        assert!(t.is_finite() && t >= 0.0, "invalid fire time: {t} s");
        let hours = t / 3600.0;
        if hours <= self.t_peak {
            return heating(hours * self.gamma_heating);
        }
        // The standard writes θmax − r·(t* − t*max·x), with t* = t·Γ. In both regimes
        // t*max·x equals t_peak·Γ (x only makes cooling start at the peak), so this is
        // θmax − r·Γ·(t − t_peak).
        // The 20 °C floor is Calcina's assumption: the standard gives no lower bound.
        // The Access Steel example SX042a draws the same floor.
        (self.theta_max - self.cooling_rate * (hours - self.t_peak)).max(20.0)
    }
}

/// Heating curve (A.1): gas temperature [°C] at the expanded time `t_star` [h].
fn heating(t_star: f64) -> f64 {
    20.0 + 1325.0
        * (1.0
            - 0.324 * (-0.2 * t_star).exp()
            - 0.204 * (-1.7 * t_star).exp()
            - 0.472 * (-19.0 * t_star).exp())
}

/// Furnace temperatures [°C] from ASTM E119-14, Table X1.1, pp. 15–16.
/// Five-minute spacing through 120 min, then ten-minute spacing through 480 min.
/// See `docs/validation/frp/README.md` for the edition and cross-check.
const E119_C: [f64; 61] = [
    // 0–60 min
    20., 538., 704., 760., 795., 821., 843., 862., 878., 892., 905., 916., 927.,
    // 65–120 min
    937., 946., 955., 963., 971., 978., 985., 991., 996., 1001., 1006., 1010.,
    // 130–240 min
    1017., 1024., 1031., 1038., 1045., 1052., 1059., 1066., 1072., 1079., 1086., 1093.,
    // 250–360 min
    1100., 1107., 1114., 1121., 1128., 1135., 1142., 1149., 1156., 1163., 1170., 1177.,
    // 370–480 min
    1184., 1191., 1198., 1204., 1211., 1218., 1225., 1232., 1239., 1246., 1253., 1260.,
];

/// ASTM E119 gas temperature [°C] at elapsed time `t` [s].
fn astm_e119(t: f64) -> f64 {
    assert!(t.is_finite() && t >= 0.0, "invalid fire time: {t} s");
    let minute = t / 60.0;
    let position = if minute < 120.0 {
        minute / 5.0
    } else {
        120.0 / 5.0 + (minute - 120.0) / 10.0
    };
    if position >= (E119_C.len() - 1) as f64 {
        return E119_C[E119_C.len() - 1];
    }
    let i = position.floor() as usize;
    E119_C[i] + position.fract() * (E119_C[i + 1] - E119_C[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use GrowthRate::{Fast, Medium, Slow};

    #[test]
    fn iso834_matches_tabulated_values() {
        // EN 1363-1 tabulated furnace temperatures.
        assert_eq!(Gas::Iso834.temperature(0.0), 20.0);
        for (min, expected) in [
            (30.0, 842.0),
            (60.0, 945.0),
            (90.0, 1006.0),
            (120.0, 1049.0),
        ] {
            let v = Gas::Iso834.temperature(min * 60.0);
            assert!((v - expected).abs() < 0.5, "{min} min: {v} vs {expected}");
        }
    }

    #[test]
    fn iso834_is_increasing() {
        let mut prev = Gas::Iso834.temperature(0.0);
        for min in 1..=240 {
            let v = Gas::Iso834.temperature(min as f64 * 60.0);
            assert!(v > prev, "not increasing at {min} min");
            prev = v;
        }
    }

    #[test]
    fn astm_e119_hits_every_table_entry() {
        let minutes = (0..=120).step_by(5).chain((130..=480).step_by(10));
        for (minute, expected) in minutes.zip(E119_C) {
            let actual = Gas::AstmE119.temperature(f64::from(minute) * 60.0);
            assert_eq!(actual, expected, "Table X1.1 at {minute} min");
        }
    }

    #[test]
    fn astm_e119_matches_control_points_and_interpolates_in_seconds() {
        // §7.1.1.1 control points, plus intermediate times on both grids.
        for (minutes, expected) in [
            (0.0, 20.0),
            (0.5, 71.8),
            (5.0, 538.0),
            (10.0, 704.0),
            (30.0, 843.0),
            (60.0, 927.0),
            (70.0, 946.0),
            (117.5, 1008.0),
            (120.0, 1010.0),
            (125.0, 1013.5),
            (240.0, 1093.0),
            (480.0, 1260.0),
            (1440.0, 1260.0),
        ] {
            let actual = Gas::AstmE119.temperature(minutes * 60.0);
            assert!((actual - expected).abs() < 1e-10, "{minutes} min: {actual}");
        }
    }

    #[test]
    #[should_panic(expected = "invalid fire time")]
    fn astm_e119_rejects_nonfinite_time() {
        Gas::AstmE119.temperature(f64::NAN);
    }

    #[test]
    fn constant_gas_ignores_time() {
        let g = Gas::Constant(700.0);
        assert_eq!(g.temperature(0.0), 700.0);
        assert_eq!(g.temperature(1e5), 700.0);
    }

    fn parametric(o: f64, b: f64, q_td: f64, growth: GrowthRate) -> Parametric {
        Parametric::new(o, b, q_td, growth).unwrap()
    }

    /// Checks (minutes, °C) points printed with one decimal by an independent script.
    fn assert_curve(fire: Parametric, points: &[(f64, f64)]) {
        for &(min, expected) in points {
            let v = Gas::Parametric(fire).temperature(min * 60.0);
            assert!((v - expected).abs() < 0.06, "{min} min: {v} vs {expected}");
        }
    }

    #[test]
    fn parametric_matches_access_steel_sx042a() {
        // Published: Γ = 5.791, t_max = 0.355 h, θmax = 1052 °C, cooling 1566 − 250 t*.
        let fire = parametric(0.1024, 1234.0, 181.8, Medium);
        // Script: Γ = 5.7912, t_peak = 21.3047 min, θmax = 1052.2573 °C (0.26 °C above
        // the published value).
        assert!((fire.gamma_heating - 5.7912).abs() < 6e-5);
        assert!((fire.t_peak * 60.0 - 21.3047).abs() < 6e-5);
        assert!((fire.theta_max - 1052.2573).abs() < 6e-5);
        assert_curve(
            fire,
            &[
                (5.0, 836.1),
                (10.0, 938.7),
                (20.0, 1043.0),
                (30.0, 842.4),
                (45.0, 480.5),
                (60.0, 118.5),
                (65.0, 20.0),
            ],
        );
    }

    #[test]
    fn parametric_with_unit_gamma_matches_dimia_cooling() {
        // (q, heating [min], θmax [°C], back at 20 °C [min]). Published: 86 and 441 min,
        // so the measured differences are 0.49 and 0.06 min.
        for (q, heating_min, theta_max, end_min) in [
            (50.0001, 15.0, 754.51, 85.51),
            (600.0, 180.0, 1107.75, 441.06),
        ] {
            let fire = parametric(0.04, 1160.0, q, Fast);
            assert!((fire.t_peak * 60.0 - heating_min).abs() < 1e-3);
            assert!((fire.theta_max - theta_max).abs() < 0.006, "q = {q}");
            let gas = Gas::Parametric(fire);
            assert!(gas.temperature((end_min - 0.02) * 60.0) > 20.0, "q = {q}");
            assert_eq!(gas.temperature((end_min + 0.02) * 60.0), 20.0, "q = {q}");
        }
    }

    #[test]
    fn parametric_intermediate_cooling_rate() {
        // Γ = 1, t*max = 1 h: r = 250·(3 − 1) = 500 °C/h.
        let fire = parametric(0.04, 1160.0, 200.0, Fast);
        assert!((fire.theta_max - 944.14).abs() < 0.006);
        assert!((fire.cooling_rate / 60.0 - 8.3333).abs() < 6e-5);
    }

    #[test]
    fn parametric_fuel_controlled() {
        // k not applied (b = 1160): Γ_lim = 0.5625.
        let fire = parametric(0.10, 1160.0, 100.0, Medium);
        assert!((fire.gamma_heating - 0.5625).abs() < 6e-5);
        assert_curve(
            fire,
            &[(10.0, 587.9), (20.0, 717.2), (30.0, 261.5), (60.0, 20.0)],
        );
        // Slow growth: O_lim = 0.01/(25/60) = 0.024, so Γ_lim = (0.024/0.04)² = 0.36.
        let fire = parametric(0.10, 1160.0, 100.0, Slow);
        assert!((fire.t_peak * 60.0 - 25.0).abs() < 1e-9);
        assert!((fire.gamma_heating - 0.36).abs() < 1e-12);
        // k applied: Γ_lim·k = 0.9039.
        let fire = parametric(0.10, 500.0, 60.0, Medium);
        assert!((fire.gamma_heating - 0.9039).abs() < 6e-5);
        assert_curve(fire, &[(10.0, 683.5), (20.0, 776.8), (30.0, 20.0)]);
    }

    #[test]
    fn trace_distinguishes_corrected_heating_and_actual_cooling() {
        let (curve, trace) = Parametric::derive(0.10, 500., 60., Medium).unwrap();
        assert_eq!(trace.regime, "fuel_controlled");
        assert!((trace.gamma_lim.unwrap() - 1.089936).abs() < 1e-10);
        assert!((trace.k - (1.0 - 1.5 * 0.2 * 660.0 / 1160.0)).abs() < 1e-12);
        assert!((trace.gamma_heating - 0.9039).abs() < 6e-5);
        assert!((trace.cooling_rate_c_per_min - trace.gamma * 250. / 60.).abs() < 1e-10);
        assert!((curve.temperature(trace.cooling_end_min * 60.) - 20.).abs() < 1e-9);
        assert_eq!(trace.cooling_equations, "A.11c, A.12");
    }

    #[test]
    fn parametric_is_continuous_at_the_peak() {
        for fire in [
            parametric(0.1024, 1234.0, 181.8, Medium), // ventilation controlled
            parametric(0.10, 500.0, 60.0, Medium),     // fuel controlled
        ] {
            let gas = Gas::Parametric(fire);
            let peak = fire.t_peak * 3600.0;
            for t in [peak - 1e-3, peak + 1e-3] {
                let v = gas.temperature(t);
                assert!((v - fire.theta_max).abs() < 0.01, "{t} s: {v}");
            }
        }
    }

    #[test]
    fn parametric_keeps_the_regime_jump() {
        // (A.9) uses 0.1 where (A.7) uses 0.2: 487.24 °C at q = 50, 754.51 °C just above.
        let fire = parametric(0.04, 1160.0, 50.0, Fast);
        assert!((fire.theta_max - 487.24).abs() < 0.006);
    }

    #[test]
    fn parametric_exact_regime_limit_is_fuel_controlled() {
        // 0.2e-3·90/0.072 is 0.25 h on paper and slightly more in floats.
        let fire = parametric(0.072, 1160.0, 90.0, Fast);
        assert_eq!(fire.t_peak, 0.25);
        // Γ_lim = (0.036/0.04)² = 0.81, not Γ = 3.24.
        assert!((fire.gamma_heating - 0.81).abs() < 1e-12);
    }

    #[test]
    fn parametric_checks_the_limits() {
        use ParametricError::{Correction, FireLoad, OpeningFactor, ThermalInertia};
        // Each input is varied alone from a base that cannot reach the factor k.
        let base = [0.04, 1160.0, 200.0];
        for (i, min, max, error) in [
            (0, 0.02, 0.20, OpeningFactor),
            (1, 100.0, 2200.0, ThermalInertia),
            (2, 50.0, 1000.0, FireLoad),
        ] {
            let build = |x: f64| {
                let mut v = base;
                v[i] = x;
                Parametric::new(v[0], v[1], v[2], Medium)
            };
            assert!(build(min).is_ok() && build(max).is_ok(), "{error}");
            for x in [min * 0.99, max * 1.01, f64::NAN, f64::INFINITY] {
                assert_eq!(build(x), Err(error), "{x}");
            }
        }
        // k ≈ −0.218 inside the permitted ranges.
        assert_eq!(Parametric::new(0.20, 100.0, 50.0, Medium), Err(Correction));
    }

    #[test]
    #[should_panic(expected = "invalid fire time")]
    fn parametric_rejects_negative_time() {
        Gas::Parametric(parametric(0.04, 1160.0, 200.0, Medium)).temperature(-1.0);
    }
}
