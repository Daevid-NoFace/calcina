//! Shared JSON interface for one comparison on retained thermal frames.

use super::{
    AciChecks, Comparison, Error, FailureTimes, InputError, Isotherm500, Parameter, Row, Shear,
    same_thermal_inputs,
};
use crate::{mesh::Mesh, project::Project};
use serde::{Deserialize, Serialize};

/// Most values accepted in one sweep, a count [–]. The web app uses the same limit.
pub const MAX_SWEEP_VALUES: usize = 10_000;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Variants {
        #[serde(rename = "project")]
        _project: serde::de::IgnoredAny,
    },
    Models {},
    Sweep {
        parameter: Field,
        face: Option<Face>,
        row: Option<usize>,
        /// Values in the selected project's units [mm, MPa or count].
        values: Vec<f64>,
    },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Face {
    Bottom,
    Top,
}

#[derive(Deserialize)]
enum Field {
    #[serde(rename = "a_mm")]
    AxisDistance,
    #[serde(rename = "diameter_mm")]
    Diameter,
    #[serde(rename = "n")]
    BarCount,
    #[serde(rename = "f_ck_mpa")]
    ConcreteStrength,
    #[serde(rename = "f_fu_mpa")]
    GfrpStrength,
}

impl Field {
    fn parameter(self, face: Option<Face>, row: Option<usize>) -> Result<Parameter, String> {
        let target = || match (face, row) {
            (Some(Face::Bottom), Some(i)) => Ok(Row::Bottom(i)),
            (Some(Face::Top), Some(i)) => Ok(Row::Top(i)),
            _ => Err("row sweeps require face and a zero-based row index"),
        };
        Ok(match self {
            Self::AxisDistance => Parameter::AxisDistanceMm(target()?),
            Self::Diameter => Parameter::DiameterMm(target()?),
            Self::BarCount => Parameter::BarCount(target()?),
            Self::GfrpStrength => Parameter::GfrpStrengthMpa(target()?),
            Self::ConcreteStrength => {
                if face.is_some() || row.is_some() {
                    return Err("f_ck_mpa applies to the whole section, omit face and row".into());
                }
                Parameter::ConcreteStrengthMpa
            }
        })
    }
}

/// Parsed comparison with an upgraded alternative project or a typed sweep.
pub struct ComparisonRequest(Operation);

enum Operation {
    Variants(Box<Project>),
    Models,
    Sweep(Parameter, Vec<f64>),
}

#[derive(Serialize)]
struct Sample {
    /// Requested input [mm, MPa or count].
    value: f64,
    times: Option<FailureTimes>,
    error: Option<String>,
}

impl ComparisonRequest {
    /// Parse the shared CLI and WASM request. B uses the ordinary project reader.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let request = serde_json::from_str(json).map_err(|e| format!("invalid comparison: {e}"))?;
        Ok(Self(match request {
            Request::Variants { .. } => {
                // Serde buffers internally tagged enums. Borrow the original object
                // separately so duplicate project fields reach the versioned reader.
                #[derive(Deserialize)]
                struct Alternative<'a> {
                    #[serde(borrow)]
                    project: &'a serde_json::value::RawValue,
                }
                let b: Alternative = serde_json::from_str(json).map_err(|e| e.to_string())?;
                Operation::Variants(Box::new(
                    Project::from_json(b.project.get()).map_err(|e| format!("project B: {e}"))?,
                ))
            }
            Request::Models {} => Operation::Models,
            Request::Sweep {
                parameter,
                face,
                row,
                values,
            } => {
                if values.is_empty() {
                    return Err("a sweep needs at least one value".into());
                }
                if values.len() > MAX_SWEEP_VALUES {
                    return Err(format!(
                        "a sweep accepts at most {MAX_SWEEP_VALUES} values, got {}",
                        values.len()
                    ));
                }
                Operation::Sweep(parameter.parameter(face, row)?, values)
            }
        }))
    }

    /// Check pair inputs before opening output files. A sweep can repair an
    /// invalid base value, so only its individual points undergo mechanical checks.
    pub fn validate(&self, base: &Project, mesh: &Mesh) -> Result<(), Error> {
        let prepare = |p: &Project| -> Result<(), InputError> {
            if p.reinforcement.as_ref().is_some_and(|r| r.has_gfrp()) {
                AciChecks::new(p, mesh)?;
            } else {
                Isotherm500::new(p, mesh)?;
                Shear::new(p, mesh)?;
            }
            Ok(())
        };
        match &self.0 {
            Operation::Variants(b) => {
                same_thermal_inputs(base, b)?;
                prepare(base)?;
                prepare(b)?;
            }
            Operation::Models => {
                AciChecks::new(base, mesh)?;
            }
            Operation::Sweep(..) => {}
        }
        Ok(())
    }

    /// Return the pair or ordered sweep samples as JSON. Preserve failed points.
    pub fn execute(
        &self,
        comparison: &Comparison<'_, impl AsRef<[f64]>>,
    ) -> Result<String, String> {
        let result = match &self.0 {
            Operation::Variants(b) => {
                serde_json::to_string(&comparison.variants(b).map_err(|e| e.to_string())?)
            }
            Operation::Models => {
                serde_json::to_string(&comparison.models().map_err(|e| e.to_string())?)
            }
            Operation::Sweep(parameter, values) => {
                let samples: Vec<_> = comparison
                    .sweep(*parameter, values)
                    .into_iter()
                    .map(|point| {
                        let (times, error) = match point.result {
                            Ok(times) => (Some(times), None),
                            Err(error) => (None, Some(error.to_string())),
                        };
                        Sample {
                            value: point.value,
                            times,
                            error,
                        }
                    })
                    .collect();
                serde_json::to_string(&samples)
            }
        };
        result.map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sweep_fields_select_the_intended_units_face_and_row() {
        let row = Row::Top(1);
        for (field, expected) in [
            ("a_mm", Parameter::AxisDistanceMm(row)),
            ("diameter_mm", Parameter::DiameterMm(row)),
            ("n", Parameter::BarCount(row)),
            ("f_fu_mpa", Parameter::GfrpStrengthMpa(row)),
            ("f_ck_mpa", Parameter::ConcreteStrengthMpa),
        ] {
            let mut request = json!({"kind":"sweep", "parameter":field, "values":[20,35]});
            if field != "f_ck_mpa" {
                request["face"] = "top".into();
                request["row"] = 1.into();
            }
            let parsed = ComparisonRequest::from_json(&request.to_string()).unwrap();
            assert!(matches!(parsed.0, Operation::Sweep(p, _) if p == expected));
        }
    }

    #[test]
    fn variants_use_the_versioned_project_reader() {
        let v2 = include_str!("../../../../../docs/examples/reinforced.json");
        let input = format!(r#"{{"kind":"variants","project":{v2}}}"#);
        let parsed = ComparisonRequest::from_json(&input).unwrap();
        let Operation::Variants(b) = parsed.0 else {
            panic!("expected variant B")
        };
        assert_eq!(b.to_json(), Project::from_json(v2).unwrap().to_json());
        assert!(
            ComparisonRequest::from_json(&input.replace("\"version\": 2", "\"version\": 4"))
                .is_err()
        );
    }

    #[test]
    fn duplicate_mechanical_properties_in_b_are_rejected_like_the_base() {
        let b = r#"{"version":3,"section":{"rect":{"b":300,"h":500}},"duration_min":15,
            "fire":"iso834","materials":{"f_ck_mpa":25,"f_ck_mpa":30}}"#;
        let error = Project::from_json(b).unwrap_err();
        let request = format!(r#"{{"kind":"variants","project":{b}}}"#);
        assert_eq!(
            ComparisonRequest::from_json(&request).err(),
            Some(format!("project B: {error}"))
        );
    }

    #[test]
    fn invalid_requests_are_distinct_from_failed_sweep_samples() {
        for input in [
            r#"{"kind":"sweep","parameter":"n","values":[1]}"#,
            r#"{"kind":"sweep","parameter":"f_ck_mpa","face":"top","values":[25]}"#,
            r#"{"kind":"sweep","parameter":"f_ck_mpa","values":[]}"#,
            r#"{"kind":"sweep","parameter":"fire","values":[1]}"#,
            r#"{"kind":"variants","project":{"version":3}}"#,
            r#"{"kind":"models","values":[1]}"#,
        ] {
            assert!(ComparisonRequest::from_json(input).is_err(), "{input}");
        }
    }

    #[test]
    fn sweep_length_is_limited() {
        let parse = |n| {
            let request = json!({"kind":"sweep", "parameter":"f_ck_mpa", "values":vec![25; n]});
            ComparisonRequest::from_json(&request.to_string())
        };
        assert!(parse(10_000).is_ok());
        let error = parse(10_001).err().expect("10,001 values must be rejected");
        assert!(
            error.contains("10000") && error.contains("10001"),
            "{error}"
        );
    }
}
