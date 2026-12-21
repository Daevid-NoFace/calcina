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
    pub fn temperature(&self, t: f64) -> f64 {
        match *self {
            Gas::Iso834 => 20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10(),
            Gas::AstmE119 => astm_e119(t),
            Gas::Constant(temp) => temp,
        }
    }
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
}
