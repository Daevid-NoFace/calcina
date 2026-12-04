//! Fire gas temperature curves.
//!
//! Time is in seconds [s], temperatures in °C.

/// Gas temperature as a function of time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gas {
    /// Standard ISO 834 / EN 1991-1-2 nominal curve
    Iso834,
    /// Constant gas temperature [°C]
    Constant(f64),
}

impl Gas {
    /// Gas temperature [°C] at time `t` [s].
    ///
    /// ISO 834 follows EN 1991-1-2 §3.2.1 eq. (3.4):
    /// θg = 20 + 345·log10(8·t + 1), with t in **minutes**.
    /// Here `t` is in seconds, so the code uses t_min = t / 60.
    pub fn temperature(&self, t: f64) -> f64 {
        match *self {
            Gas::Iso834 => 20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10(),
            Gas::Constant(temp) => temp,
        }
    }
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
    fn constant_gas_ignores_time() {
        let g = Gas::Constant(700.0);
        assert_eq!(g.temperature(0.0), 700.0);
        assert_eq!(g.temperature(1e5), 700.0);
    }
}
