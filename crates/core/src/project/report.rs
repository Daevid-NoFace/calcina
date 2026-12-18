//! Optional v2 document settings. Only the web client resolves display defaults.

use serde::{Deserialize, Serialize};

/// Report preferences, independent of all solver inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// File-only identification, excluded from shared links.
    #[serde(skip_serializing_if = "Option::is_none")]
    identity: Option<Identity>,
    /// Document language, independent of the interface.
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<Language>,
    /// Time selected on the map [min].
    #[serde(skip_serializing_if = "Option::is_none")]
    minute: Option<u32>,
    /// Bending directions to include.
    #[serde(skip_serializing_if = "Option::is_none")]
    directions: Option<Directions>,
    /// Appendices following the mandatory summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    annexes: Option<Vec<Annex>>,
    /// Methods selected within appendix F.
    #[serde(skip_serializing_if = "Option::is_none")]
    methods: Option<Vec<Method>>,
    /// Map selections in insertion order, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pins: Vec<Pin>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    element: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    Es,
    En,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Directions {
    Auto,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Annex {
    A,
    B,
    C,
    D,
    E,
    F,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Method {
    Isotherm500,
    Zones,
    Shear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Face {
    Bottom,
    Top,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Pin {
    Point {
        /// Distance from the left [mm].
        x_mm: f64,
        /// Distance from the bottom [mm].
        y_mm: f64,
        color: u8,
        num: u32,
    },
    Bar {
        face: Face,
        /// Zero-based row within the face [–].
        row: u32,
        /// Zero-based position within the row [–].
        index: u32,
        color: u8,
        num: u32,
    },
}

impl Report {
    pub(super) fn validate(&self) -> Result<(), super::ProjectError> {
        let mut colors = [false; 6];
        let mut last = 0;
        for pin in &self.pins {
            let (Pin::Bar { color, num, .. } | Pin::Point { color, num, .. }) = pin;
            let slot = usize::from(*color);
            if slot >= colors.len() || colors[slot] || *num <= last {
                return Err(super::ProjectError::Json(
                    "invalid report pin order or color".into(),
                ));
            }
            colors[slot] = true;
            last = *num;
        }
        Ok(())
    }
}
