//! Current and maximum nodal temperatures for the mechanics of a cooling fire.
//!
//! Under a parametric fire a property may follow the current temperature T or
//! the maximum T_max reached so far. This module is the only place that
//! computes T_max and the only one that says which material uses which.

use crate::project::Fire;
use crate::reinforcement::ReinforcementMaterial;
use crate::standards::ec2_2004::SteelType;

/// Nodal temperatures [°C] at one time, with their history if it matters.
///
/// Any `&[f64]` or `&Vec<f64>` converts into a field without history, which is
/// enough for nominal fires.
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
    /// Nodal temperatures now [°C].
    current: &'a [f64],
    /// Nodal maxima up to now [°C], only for parametric fires.
    maximum: Option<&'a [f64]>,
}

impl<'a, T: AsRef<[f64]> + ?Sized> From<&'a T> for Field<'a> {
    fn from(current: &'a T) -> Self {
        Self {
            current: current.as_ref(),
            maximum: None,
        }
    }
}

impl<'a> Field<'a> {
    /// Nodal temperatures now [°C].
    pub(super) fn current(&self) -> &'a [f64] {
        self.current
    }

    /// Nodal maxima [°C], absent for a field without history.
    pub(super) fn maximum(&self) -> Option<&'a [f64]> {
        self.maximum
    }

    /// Temperatures [°C] that govern the concrete, EN 1992-1-2:2004 §3.2.2.1(7):
    /// concrete does not recover on cooling.
    pub(super) fn concrete(&self) -> &'a [f64] {
        self.maximum.unwrap_or(self.current)
    }

    /// Temperatures [°C] that govern strength and modulus of bars and stirrups.
    ///
    /// Hot-rolled steel recovers, EN 1992-1-2:2004 §3.2.3(5). Keeping the maximum
    /// for cold-worked steel and GFRP is a Calcina assumption.
    pub(super) fn reinforcement(
        &self,
        material: ReinforcementMaterial,
        steel: SteelType,
    ) -> &'a [f64] {
        match (material, steel) {
            (ReinforcementMaterial::Steel {}, SteelType::HotRolled) => self.current,
            _ => self.concrete(),
        }
    }
}

/// Running nodal maximum over the frames of one fire.
///
/// Feed one frame per minute from minute zero. The maximum is taken over those
/// frames node by node, and interpolated or contoured afterwards. Against the
/// solver's 30 s steps it was measured up to 0.6 °C lower at 20–60 mm depth.
/// Nearer the surface see `docs/validation/parametric_fire/README.md`.
pub struct ThermalHistory {
    parametric: bool,
    /// Empty until the first parametric frame.
    maximum: Vec<f64>,
}

impl ThermalHistory {
    /// Start a history for a project's fire.
    pub fn new(fire: Fire) -> Self {
        Self {
            parametric: matches!(fire, Fire::Parametric(_)),
            maximum: Vec::new(),
        }
    }

    /// Add the next frame [°C] and return the field to check at that time.
    ///
    /// Nominal fires store nothing. A frame of the wrong length is accepted here
    /// and rejected by the mechanics.
    pub fn advance<'a>(&'a mut self, t: &'a [f64]) -> Field<'a> {
        if !self.parametric {
            return t.into();
        }
        // ponytail: minute sampling keeps WASM memory unchanged; feed the
        // per-step maximum if the gap documented above ever matters.
        if self.maximum.is_empty() {
            self.maximum = t.to_vec();
        } else {
            for (maximum, &now) in self.maximum.iter_mut().zip(t) {
                *maximum = maximum.max(now);
            }
        }
        Field {
            current: t,
            maximum: Some(&self.maximum),
        }
    }
}

/// The SX042a parametric fire, for the tests of the mechanics.
#[cfg(test)]
pub(super) fn parametric_fire() -> Fire {
    serde_json::from_str(r#"{"parametric":{"o":0.1024,"b":1234,"q_td":181.8,"growth":"medium"}}"#)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametric_maximum_is_per_node_and_nominal_keeps_the_current_field() {
        let frames = [[20.0, 500.0], [400.0, 300.0], [100.0, 600.0]];
        let maxima = [[20.0, 500.0], [400.0, 500.0], [400.0, 600.0]];
        let mut parametric = ThermalHistory::new(parametric_fire());
        let mut nominal = ThermalHistory::new(Fire::Iso834);
        for (frame, maximum) in frames.iter().zip(maxima) {
            let field = parametric.advance(frame);
            assert_eq!(field.current(), frame);
            assert_eq!(field.concrete(), maximum);
            let field = nominal.advance(frame);
            assert_eq!(field.concrete(), frame);
            assert!(field.maximum().is_none());
        }
    }
}
