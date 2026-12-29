//! Resistance curve checks and EN 1992-1-2:2004 Annex B.1 class limits.

use serde::Serialize;

use super::super::{Bending, EquilibriumError};

/// Flexural resistance at one minute and in one bending direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Resistance {
    /// An equilibrium was found.
    Calculated {
        /// Signed moment [N·m].
        moment: f64,
    },
    /// No concrete survives the isotherm. The method assigns zero resistance.
    NoConcrete,
    /// A zero reference concrete factor leaves no effective concrete in the zone method.
    NoEffectiveConcrete,
    /// No active longitudinal bar can carry tension in this direction.
    NoTensionReinforcement,
    /// The point has no reliable resistance.
    Indeterminate {
        /// Cause of the missing result.
        reason: EquilibriumError,
    },
    /// A slab has heat exchange on at least one lateral symmetry plane.
    SlabLateralExposure,
}

impl Resistance {
    /// Signed resistance [N·m] when known. No effective concrete gives zero.
    pub fn moment(self) -> Option<f64> {
        match self {
            Self::Calculated { moment } => Some(moment),
            Self::NoConcrete | Self::NoEffectiveConcrete | Self::NoTensionReinforcement => {
                Some(0.0)
            }
            Self::Indeterminate { .. } | Self::SlabLateralExposure => None,
        }
    }
}

/// Both bending resistances at an integer minute.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ResistancePoint {
    /// Elapsed fire time [min].
    pub minute: usize,
    /// Resistance with the top in compression.
    pub sagging: Resistance,
    /// Resistance with the bottom in compression.
    pub hogging: Resistance,
}

/// Time of the first loss of sufficient flexural resistance.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum FailureTime {
    /// First undershoot located between consecutive known samples.
    Failed {
        /// Interpolated failure time [min].
        minute: f64,
    },
    /// The demand was covered for the full input duration.
    Survived {
        /// Last evaluated time [min].
        through_min: usize,
    },
    /// A missing result prevents locating the first undershoot.
    Indeterminate {
        /// First unresolved sample [min].
        first_unknown_min: usize,
    },
}

/// Comparison with the project's signed design moment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DemandCheck {
    /// No moment was supplied.
    NoDemand,
    /// The supplied moment was zero.
    ZeroDemand,
    /// The method is inapplicable because of lateral slab exposure.
    SlabLateralExposure,
    /// A nonzero demand selected one of the two curves.
    Checked {
        /// Signed design moment [kN·m].
        demand_knm: f64,
        /// Direction selected by the demand's sign.
        bending: Bending,
        /// First failure or information available about it.
        failure: FailureTime,
        /// Last verified time from the start [min]. Absent if minute zero failed
        /// or was indeterminate.
        verified_through_min: Option<f64>,
        /// Largest verified class [min] allowed by Table B.1, from R60 to R240.
        /// With an indeterminate failure time this class is a lower bound.
        /// Absent unless the fire is ISO 834.
        class_r_min: Option<u16>,
        /// Highest numerical threshold [min] without a Table B.1 check: methods
        /// other than the 500 °C isotherm, and any fire other than ISO 834.
        #[serde(skip_serializing_if = "Option::is_none")]
        numerical_threshold_min: Option<u16>,
        /// Whether the demand is verified at 30 minutes from the start.
        verified_30_min: bool,
    },
}

/// Full flexural calculation for a sequence of minute frames.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResistanceSeries {
    /// Original reference width [m]. Table B.1 uses this width for the isotherm method.
    pub reference_width: f64,
    /// Samples from minute 0 onwards.
    pub points: Vec<ResistancePoint>,
    /// Zone setbacks [m] by minute and normalized section edge. A missing frame
    /// means no effective concrete or an unsupported slab. Omitted for B.1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setbacks_m: Option<Vec<Option<Vec<f64>>>>,
    /// Flexural check of the signed action, if applicable.
    pub demand: DemandCheck,
    /// Highest class supported by the reference width alone [min], if Table B.1
    /// applies (500 °C isotherm under ISO 834).
    pub width_class_limit_min: Option<u16>,
}

/// EN 1992-1-2:2004 Table B.1(a), standard-fire widths [m].
pub(super) const STANDARD_WIDTHS: [(u16, f64); 5] = [
    (60, 0.090),
    (90, 0.120),
    (120, 0.160),
    (180, 0.200),
    (240, 0.280),
];

pub(super) fn verified_class(width: f64, through: f64) -> Option<u16> {
    STANDARD_WIDTHS
        .iter()
        .rev()
        .find(|&&(class, minimum)| width >= minimum && through >= f64::from(class))
        .map(|&(class, _)| class)
}

pub(super) fn check_demand(
    points: &[ResistancePoint],
    demand: Option<f64>,
    width: Option<f64>,
) -> DemandCheck {
    let Some(demand_knm) = demand else {
        return DemandCheck::NoDemand;
    };
    if demand_knm == 0.0 {
        return DemandCheck::ZeroDemand;
    }
    let bending = if demand_knm > 0.0 {
        Bending::Sagging
    } else {
        Bending::Hogging
    };
    let selected = |point: &ResistancePoint| match bending {
        Bending::Sagging => point.sagging,
        Bending::Hogging => point.hogging,
    };
    if points
        .first()
        .is_some_and(|p| selected(p) == Resistance::SlabLateralExposure)
    {
        return DemandCheck::SlabLateralExposure;
    }
    let capacities = points
        .iter()
        .map(|p| selected(p).moment().map(|m| m.abs() / 1000.0));
    let (failure, through) = first_failure(capacities, demand_knm.abs());
    DemandCheck::Checked {
        demand_knm,
        bending,
        failure,
        verified_through_min: through,
        class_r_min: through
            .zip(width)
            .and_then(|(minute, width)| verified_class(width, minute)),
        numerical_threshold_min: through.filter(|_| width.is_none()).and_then(|minute| {
            [30, 60, 90, 120, 180, 240]
                .into_iter()
                .rev()
                .find(|&threshold| minute >= f64::from(threshold))
        }),
        verified_30_min: through.is_some_and(|minute| minute >= 30.0),
    }
}

/// Compare consecutive minute samples and stop at the first gap or undershoot.
pub(super) fn first_failure(
    capacities: impl Iterator<Item = Option<f64>>,
    required: f64,
) -> (FailureTime, Option<f64>) {
    let mut previous = None;
    let mut through = None;
    for (minute, value) in capacities.enumerate() {
        let Some(capacity) = value else {
            return (
                FailureTime::Indeterminate {
                    first_unknown_min: minute,
                },
                through,
            );
        };
        if capacity < required {
            let crossing =
                previous.map(|p: f64| (minute - 1) as f64 + (p - required) / (p - capacity));
            return (
                FailureTime::Failed {
                    minute: crossing.unwrap_or(0.0),
                },
                crossing,
            );
        }
        through = Some(minute as f64);
        previous = Some(capacity);
    }
    (
        FailureTime::Survived {
            through_min: through.unwrap_or(0.0) as usize,
        },
        through,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(last: usize, mut hogging: impl FnMut(usize) -> Resistance) -> Vec<ResistancePoint> {
        (0..=last)
            .map(|minute| ResistancePoint {
                minute,
                sagging: Resistance::Calculated { moment: 1e6 },
                hogging: hogging(minute),
            })
            .collect()
    }

    #[test]
    fn negative_demand_uses_hogging_and_interpolates_failure() {
        let series = points(130, |minute| Resistance::Calculated {
            moment: -1000.0 * (340.5 - minute as f64),
        });
        let result = check_demand(&series, Some(-220.0), Some(0.15));
        let DemandCheck::Checked {
            bending,
            failure: FailureTime::Failed { minute },
            class_r_min,
            verified_30_min,
            ..
        } = result
        else {
            panic!("expected interpolated failure, got {result:?}");
        };
        assert_eq!(bending, Bending::Hogging);
        assert!((minute - 120.5).abs() < 1e-12);
        assert_eq!(class_r_min, Some(90));
        assert!(verified_30_min);
    }

    #[test]
    fn missing_point_preserves_only_the_contiguous_verified_class() {
        let series = points(130, |minute| match minute {
            76 => Resistance::Indeterminate {
                reason: EquilibriumError::NoBracket,
            },
            120.. => Resistance::NoConcrete,
            _ => Resistance::Calculated { moment: -150e3 },
        });
        let result = check_demand(&series, Some(-150.0), Some(0.30));
        let DemandCheck::Checked {
            failure,
            class_r_min,
            verified_through_min,
            ..
        } = result
        else {
            panic!("expected checked demand");
        };
        assert!(matches!(
            failure,
            FailureTime::Indeterminate {
                first_unknown_min: 76
            }
        ));
        assert_eq!(class_r_min, Some(60));
        assert_eq!(verified_through_min, Some(75.0));
    }

    #[test]
    fn equality_qualifies_and_zero_demand_skips_classification() {
        let series = points(30, |_| Resistance::Calculated { moment: -100e3 });
        assert_eq!(
            check_demand(&series, Some(0.0), Some(1.0)),
            DemandCheck::ZeroDemand
        );
        assert_eq!(
            check_demand(&series, None, Some(1.0)),
            DemandCheck::NoDemand
        );
        let result = check_demand(&series, Some(-100.0), Some(1.0));
        assert!(matches!(
            result,
            DemandCheck::Checked {
                failure: FailureTime::Survived { through_min: 30 },
                class_r_min: None,
                verified_30_min: true,
                ..
            }
        ));
    }

    #[test]
    fn no_concrete_is_zero_and_can_fail_at_minute_zero() {
        let series = points(1, |_| Resistance::NoConcrete);
        let result = check_demand(&series, Some(-100.0), Some(1.0));
        assert!(matches!(
            result,
            DemandCheck::Checked {
                failure: FailureTime::Failed { minute: 0.0 },
                class_r_min: None,
                verified_through_min: None,
                ..
            }
        ));
    }

    #[test]
    fn zone_threshold_is_numerical_without_an_isotherm_width_limit() {
        let series = points(120, |_| Resistance::Calculated { moment: -100e3 });
        assert!(matches!(
            check_demand(&series, Some(-100.0), None),
            DemandCheck::Checked {
                failure: FailureTime::Survived { through_min: 120 },
                class_r_min: None,
                numerical_threshold_min: Some(120),
                ..
            }
        ));
    }
}
