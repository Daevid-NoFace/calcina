//! Versioned project file (JSON): a section template, optional per-edge exposures, a fire
//! and a duration. Pure data and validation, no I/O: the caller reads and writes the text.
//!
//! Lengths are in millimetres in the file; [`Shape::template`] converts to metres.
//!
//! ```json
//! {
//!   "version": 1,
//!   "section": { "tee": { "bf": 480, "hf": 160, "bw": 160, "h": 480 } },
//!   "exposure": ["fire", "fire", "fire", "adiabatic", "ambient", "adiabatic", "fire", "fire"],
//!   "fire": "iso834",
//!   "duration_min": 120
//! }
//! ```
//!
//! `exposure` is optional (template defaults) and lists one entry per [`Template`] edge in
//! its vertex order. [`Project::from_json`] checks only the schema; geometry is validated
//! by [`Project::section`].

use crate::section::{Exposure, Section, SectionError, Template};
use serde::{Deserialize, Serialize};

/// Current (and only) project file version.
pub const VERSION: u32 = 1;

/// Section shape of a project; all lengths in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// Rectangle
    Rect {
        /// Width [mm]
        b: f64,
        /// Height [mm]
        h: f64,
    },
    /// Slab strip
    Slab {
        /// Depth [mm]
        h: f64,
    },
    /// T section
    Tee {
        /// Flange width [mm]
        bf: f64,
        /// Flange height [mm]
        hf: f64,
        /// Web width [mm]
        bw: f64,
        /// Total height [mm]
        h: f64,
    },
    /// I section
    IBeam {
        /// Top flange width [mm]
        bft: f64,
        /// Top flange height [mm]
        hft: f64,
        /// Web width [mm]
        bw: f64,
        /// Bottom flange width [mm]
        bfb: f64,
        /// Bottom flange height [mm]
        hfb: f64,
        /// Total height [mm]
        h: f64,
    },
}

impl Shape {
    /// The template in metres (each length divided by 1000).
    pub fn template(&self) -> Template {
        match *self {
            Shape::Rect { b, h } => Template::Rect {
                b: b / 1000.0,
                h: h / 1000.0,
            },
            Shape::Slab { h } => Template::Slab { h: h / 1000.0 },
            Shape::Tee { bf, hf, bw, h } => Template::Tee {
                bf: bf / 1000.0,
                hf: hf / 1000.0,
                bw: bw / 1000.0,
                h: h / 1000.0,
            },
            Shape::IBeam {
                bft,
                hft,
                bw,
                bfb,
                hfb,
                h,
            } => Template::IBeam {
                bft: bft / 1000.0,
                hft: hft / 1000.0,
                bw: bw / 1000.0,
                bfb: bfb / 1000.0,
                hfb: hfb / 1000.0,
                h: h / 1000.0,
            },
        }
    }
}

/// Fire curve of a project.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Fire {
    /// ISO 834 standard fire
    #[serde(rename = "iso834")]
    Iso834,
}

/// A simulation project as stored in the JSON file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// File format version; must be [`VERSION`]
    pub version: u32,
    /// Section shape
    pub section: Shape,
    /// One exposure per template edge, in [`Template`] vertex order; `None` = template defaults.
    /// Indexes the raw template outline, before [`Section::new`] drops zero-length edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposure: Option<Vec<Exposure>>,
    /// Fire curve
    pub fire: Fire,
    /// Fire duration [min]
    pub duration_min: u32,
}

/// Why a project could not be loaded or turned into a section.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectError {
    /// Invalid JSON or schema violation (message includes line and column)
    Json(String),
    /// The file's `version` is not [`VERSION`]
    UnsupportedVersion(u32),
    /// The exposure list does not have one entry per template edge
    ExposureCount {
        /// Number of template edges
        expected: usize,
        /// Number of entries in the file
        got: usize,
    },
    /// The geometry is invalid
    Section(SectionError),
    /// `duration_min` is zero
    InvalidDuration,
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(msg) => write!(f, "invalid project file: {msg}"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported project version {v} (expected {VERSION})")
            }
            Self::ExposureCount { expected, got } => {
                write!(
                    f,
                    "exposure has {got} entries, the section has {expected} edges"
                )
            }
            Self::Section(e) => write!(f, "invalid section: {e}"),
            Self::InvalidDuration => write!(f, "duration_min must be greater than zero"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<SectionError> for ProjectError {
    fn from(e: SectionError) -> Self {
        Self::Section(e)
    }
}

impl Project {
    /// The validating constructor: checks version, schema and `duration_min`. A `Project`
    /// built in code is not checked for version or duration. A non-integer or negative
    /// `version` is a schema error ([`ProjectError::Json`]), not `UnsupportedVersion`.
    ///
    /// The version is read first, so a file from a
    /// newer version reports [`ProjectError::UnsupportedVersion`] whatever else it holds.
    /// Geometry is not validated here: see [`Project::section`].
    pub fn from_json(s: &str) -> Result<Project, ProjectError> {
        // No deny_unknown_fields: only the version is read here.
        #[derive(Deserialize)]
        struct Header {
            version: u32,
        }
        let header: Header =
            serde_json::from_str(s).map_err(|e| ProjectError::Json(e.to_string()))?;
        if header.version != VERSION {
            return Err(ProjectError::UnsupportedVersion(header.version));
        }
        let p: Project = serde_json::from_str(s).map_err(|e| ProjectError::Json(e.to_string()))?;
        if p.duration_min == 0 {
            return Err(ProjectError::InvalidDuration);
        }
        Ok(p)
    }

    /// Pretty-printed JSON of the project.
    pub fn to_json(&self) -> String {
        // Serialization cannot fail. Non-finite lengths are written as `null`, which `from_json`
        // rejects; such a project is invalid anyway (`section()` rejects it).
        serde_json::to_string_pretty(self).expect("project serialization cannot fail")
    }

    /// Builds the validated [`Section`]: template geometry (errors as
    /// [`ProjectError::Section`]) with the `exposure` list applied, if any.
    pub fn section(&self) -> Result<Section, ProjectError> {
        let mut edges = self.section.template().edges()?;
        if let Some(exp) = &self.exposure {
            if exp.len() != edges.len() {
                return Err(ProjectError::ExposureCount {
                    expected: edges.len(),
                    got: exp.len(),
                });
            }
            for (edge, &e) in edges.iter_mut().zip(exp) {
                edge.exposure = e;
            }
        }
        Ok(Section::new(edges)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Exposure::{Adiabatic, Ambient, Fire as F};

    fn shapes() -> Vec<Shape> {
        vec![
            Shape::Rect {
                b: 0.1 + 0.2,
                h: 1000.0 / 3.0,
            },
            // Values that parse 1 ULP off without serde_json's `float_roundtrip`.
            Shape::Rect {
                b: 0.012931885156109605,
                h: 0.9636962658314593,
            },
            Shape::Slab { h: 1000.0 / 3.0 },
            Shape::Tee {
                bf: 480.0,
                hf: 0.1 + 0.2,
                bw: 0.0037795740935921388,
                h: 1000.0 / 3.0 + 200.0,
            },
            Shape::IBeam {
                bft: 300.0,
                hft: 0.1 + 0.2 + 50.0,
                bw: 100.0,
                bfb: 1000.0 / 3.0,
                hfb: 60.0,
                h: 480.0,
            },
        ]
    }

    fn proj(section: Shape, exposure: Option<Vec<Exposure>>) -> Project {
        Project {
            version: 1,
            section,
            exposure,
            fire: Fire::Iso834,
            duration_min: 90,
        }
    }

    #[test]
    fn round_trip_is_bit_exact() {
        for s in shapes() {
            let n = s.template().edges().unwrap().len();
            for exp in [None, Some(vec![F; n]), Some(vec![Adiabatic; n])] {
                let p = proj(s, exp);
                assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
            }
        }
    }

    #[test]
    fn tee_project_equals_constructor() {
        let s = Shape::Tee {
            bf: 480.0,
            hf: 160.0,
            bw: 160.0,
            h: 480.0,
        };
        let p = proj(s, None);
        assert_eq!(
            p.section().unwrap(),
            Section::tee(
                480.0 / 1000.0,
                160.0 / 1000.0,
                160.0 / 1000.0,
                480.0 / 1000.0
            )
            .unwrap()
        );
        let exp = vec![F, Ambient, F, Adiabatic, Ambient, Adiabatic, F, F];
        let sec = proj(s, Some(exp)).section().unwrap();
        let at = |x: f64, y: f64| {
            sec.edges()
                .iter()
                .find(|e| (e.start[0] - x).abs() < 1e-12 && (e.start[1] - y).abs() < 1e-12)
                .unwrap()
                .exposure
        };
        // Web bottom-right vertex starts the web's right side; web bottom-left starts the bottom.
        assert_eq!(at(0.32, 0.0), Ambient);
        assert_eq!(at(0.16, 0.0), F);
    }

    #[test]
    fn template_vertex_order_contract() {
        // bw == bf: two zero-length flange-end edges in the raw outline.
        let s = Shape::Tee {
            bf: 160.0,
            hf: 100.0,
            bw: 160.0,
            h: 400.0,
        };
        let raw = s.template().edges().unwrap();
        assert_eq!(raw.len(), 8);
        let p = proj(s, Some(vec![F; 8]));
        let sec = p.section().unwrap();
        assert!(sec.edges().len() < 8);
        let p = proj(s, Some(vec![F; 7]));
        assert_eq!(
            p.section(),
            Err(ProjectError::ExposureCount {
                expected: 8,
                got: 7
            })
        );
    }

    const TEE: &str = r#"{"version":1,"section":{"tee":{"bf":480,"hf":160,"bw":160,"h":480}},"fire":"iso834","duration_min":120}"#;

    #[test]
    fn errors() {
        assert!(matches!(
            Project::from_json("{"),
            Err(ProjectError::Json(_))
        ));
        let top = TEE.replace("\"fire\"", "\"typo\":1,\"fire\"");
        assert!(matches!(
            Project::from_json(&top),
            Err(ProjectError::Json(_))
        ));
        let nested = TEE.replace("\"h\":480", "\"h\":480,\"typo\":1");
        assert!(matches!(
            Project::from_json(&nested),
            Err(ProjectError::Json(_))
        ));
        assert_eq!(
            Project::from_json(r#"{"version":2,"nonsense":true}"#),
            Err(ProjectError::UnsupportedVersion(2))
        );
        assert!(matches!(
            Project::from_json(&TEE.replace("\"version\":1,", "")),
            Err(ProjectError::Json(_))
        ));
        let bad = TEE.replace("\"bf\":480", "\"bf\":0");
        let p = Project::from_json(&bad).unwrap();
        assert_eq!(
            p.section(),
            Err(ProjectError::Section(SectionError::InvalidDimension {
                name: "bf"
            }))
        );
        assert_eq!(
            Project::from_json(&TEE.replace("120", "0")),
            Err(ProjectError::InvalidDuration)
        );
    }

    #[test]
    fn serialized_form() {
        let p = proj(Shape::Slab { h: 200.0 }, None);
        let j = p.to_json();
        assert!(!j.contains("exposure") && !j.contains("null"));
        assert!(j.contains("\"iso834\""));
        let j = proj(
            Shape::Slab { h: 200.0 },
            Some(vec![F, Adiabatic, Ambient, Adiabatic]),
        )
        .to_json();
        for w in ["\"fire\"", "\"adiabatic\"", "\"ambient\""] {
            assert!(j.contains(w), "{w}");
        }
    }

    #[test]
    fn example_tee_file() {
        let p = Project::from_json(include_str!("../../../docs/examples/tee.json")).unwrap();
        assert_eq!(
            p.section().unwrap(),
            Section::tee(0.48, 0.16, 0.16, 0.48).unwrap()
        );
    }
}
