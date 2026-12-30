//! Versioned project file (JSON) for thermal analysis and optional mechanical inputs.
//! Pure data and validation, no I/O: the caller reads and writes the text.
//!
//! Lengths are in millimetres in the file; [`Shape::template`] converts to metres.
//!
//! ```json
//! {
//!   "version": 4,
//!   "section": { "tee": { "bf": 480, "hf": 160, "bw": 160, "h": 480 } },
//!   "exposure": ["fire", "fire", "fire", "adiabatic", "ambient", "adiabatic", "fire", "fire"],
//!   "fire": "iso834",
//!   "duration_min": 120,
//!   "reinforcement": { "bottom": [{ "n": 3, "diameter_mm": 16, "a_mm": 35, "material": { "type": "steel" } }] },
//!   "materials": { "f_ck_mpa": 30 },
//!   "actions": { "m_ed_fi_knm": 60 }
//! }
//! ```
//!
//! `exposure` is optional (template defaults) and lists one entry per [`Template`] edge in
//! its vertex order. [`Project::from_json`] checks the schema; [`Project::section`] validates
//! geometry and mechanical inputs.

mod report;
mod v2;
pub use report::Report;

use crate::fire::{Gas, GrowthRate, Parametric, ParametricError};
use crate::reinforcement::{
    Actions, Bar, Materials, MechanicalInputError, PlacedRow, Reinforcement,
};
use crate::section::{Exposure, Section, SectionError, Template};
use serde::de::{IntoDeserializer, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};

/// Current project file version. The reader also accepts versions 1 to 3.
pub const VERSION: u32 = 4;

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

/// Annex A inputs preserved in the file, including the original growth rate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametricInput {
    /// Opening factor [m^½].
    pub o: f64,
    /// Thermal inertia [J/(m²·s^½·K)].
    pub b: f64,
    /// Design fire load per total enclosure area [MJ/m²].
    pub q_td: f64,
    /// Fire growth rate defining the minimum time to peak.
    #[serde(deserialize_with = "growth_name")]
    pub growth: GrowthRate,
}

// Like the FRP model name, a growth rate must be a string, never a tagged object.
fn growth_name<'de, D: Deserializer<'de>>(d: D) -> Result<GrowthRate, D::Error> {
    GrowthRate::deserialize(String::deserialize(d)?.into_deserializer())
}

/// Validated inputs and their derived gas curve. Only the inputs are saved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ParametricFire {
    #[serde(flatten)]
    input: ParametricInput,
    #[serde(skip)]
    curve: Parametric,
}

/// Require an object instead of a positional array. Forward entries directly
/// so the target type can still detect duplicate keys.
pub(crate) fn object_only<'de, D, T>(d: D, expected: &'static str) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(&'static str, std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(self.0)
        }

        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }

    d.deserialize_map(Object(expected, std::marker::PhantomData))
}

impl<'de> Deserialize<'de> for ParametricFire {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let input: ParametricInput = object_only(d, "a parametric fire object")?;
        Self::try_from(input).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<ParametricInput> for ParametricFire {
    type Error = ParametricError;

    fn try_from(input: ParametricInput) -> Result<Self, Self::Error> {
        let curve = Parametric::new(input.o, input.b, input.q_td, input.growth)?;
        Ok(Self { input, curve })
    }
}

impl ParametricFire {
    /// Analytical time of the gas peak [min].
    pub fn peak_min(self) -> f64 {
        self.curve.peak_min()
    }

    /// Original compartment inputs for applicability checks and reports.
    pub fn input(self) -> ParametricInput {
        self.input
    }
}

/// Fire curve of a project.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Fire {
    /// ISO 834 standard fire
    #[serde(rename = "iso834")]
    Iso834,
    /// ASTM E119 standard fire, available from version 3.
    #[serde(rename = "astm_e119")]
    AstmE119,
    /// EN 1991-1-2 Annex A fire with cooling, available from version 4.
    #[serde(rename = "parametric")]
    Parametric(ParametricFire),
}

/// Maximum parametric duration accepted by the CLI and WASM [min].
pub const MAX_PARAMETRIC_MINUTES: u32 = 480;

impl Fire {
    /// Gas curve at each minute [°C], exposed convection [W/(m²·K)] and
    /// the analytical Annex A trace when applicable.
    pub fn thermal_trace(self, minutes: u32) -> serde_json::Value {
        let gas = self.gas();
        let mut trace = serde_json::json!({
            "fire": self,
            "gas_c": (0..=minutes).map(|m| gas.temperature(f64::from(m) * 60.0)).collect::<Vec<_>>(),
            "exposed_h_w_m2_k": crate::section::h_exposed(gas),
        });
        if let Self::Parametric(fire) = self {
            let ParametricInput { o, b, q_td, growth } = fire.input();
            let (_, annex) =
                Parametric::derive(o, b, q_td, growth).expect("validated parametric inputs");
            trace["annex_a"] = serde_json::json!(annex);
        }
        trace
    }

    /// Gas curve to pass to [`Section::boundaries_for`] for the exposed edges.
    pub fn gas(self) -> Gas {
        match self {
            Self::Iso834 => Gas::Iso834,
            Self::AstmE119 => Gas::AstmE119,
            Self::Parametric(fire) => Gas::Parametric(fire.curve),
        }
    }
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
    /// Optional steel, GFRP or hybrid reinforcement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reinforcement: Option<Reinforcement>,
    /// Optional mechanical material properties; absent uses [`Materials::default`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub materials: Option<Materials>,
    /// Optional design actions in the fire situation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<Actions>,
    /// Optional web document settings. Never used by the solvers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<Report>,
}

/// Why a project could not be loaded or turned into a section.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectError {
    /// Invalid JSON or schema violation (message includes line and column)
    Json(String),
    /// The file's version is not supported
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
    /// The mechanical inputs failed validation.
    Mechanical(MechanicalInputError),
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(msg) => write!(f, "invalid project file: {msg}"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported project version {v}")
            }
            Self::ExposureCount { expected, got } => {
                write!(
                    f,
                    "exposure has {got} entries, the section has {expected} edges"
                )
            }
            Self::Section(e) => write!(f, "invalid section: {e}"),
            Self::InvalidDuration => write!(f, "duration_min must be greater than zero"),
            Self::Mechanical(e) => write!(f, "{e}"),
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
    /// Version 1 stays thermal-only. Version 2 rows and stirrups become explicit steel.
    /// See [`Project::section`] for the second stage of validation.
    pub fn from_json(s: &str) -> Result<Project, ProjectError> {
        Self::from_json_up_to(s, VERSION)
    }

    /// Read and upgrade a project only if the caller supports the original file version.
    /// Editors can use this to avoid losing fields they cannot save.
    pub fn from_json_up_to(s: &str, max_version: u32) -> Result<Project, ProjectError> {
        // Inspect the header before decoding the body. Track the presence of v2 fields so
        // a v1 file with a v2-only key still fails even if the key's value is null.
        fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
            serde::de::IgnoredAny::deserialize(d).map(|_| true)
        }
        #[derive(Deserialize)]
        struct Header {
            version: u32,
            #[serde(default, deserialize_with = "present")]
            reinforcement: bool,
            #[serde(default, deserialize_with = "present")]
            materials: bool,
            #[serde(default, deserialize_with = "present")]
            actions: bool,
            #[serde(default, deserialize_with = "present")]
            report: bool,
        }
        let header: Header =
            serde_json::from_str(s).map_err(|e| ProjectError::Json(e.to_string()))?;
        if !(1..=VERSION.min(max_version)).contains(&header.version) {
            return Err(ProjectError::UnsupportedVersion(header.version));
        }
        if header.version == 1
            && (header.reinforcement || header.materials || header.actions || header.report)
        {
            return Err(ProjectError::Json(
                "reinforcement, materials, actions and report require project version 2".into(),
            ));
        }
        let mut p: Project = if header.version == 2 {
            v2::read(s)
        } else {
            serde_json::from_str(s)
        }
        .map_err(|e| ProjectError::Json(e.to_string()))?;
        if header.version < 4 && matches!(p.fire, Fire::Parametric(_)) {
            return Err(ProjectError::Json(
                "parametric fire requires project version 4".into(),
            ));
        }
        if header.version < 3 && p.fire == Fire::AstmE119 {
            return Err(ProjectError::Json(
                "ASTM E119 requires project version 3".into(),
            ));
        }
        if p.duration_min == 0 {
            return Err(ProjectError::InvalidDuration);
        }
        if let Some(report) = &p.report {
            report.validate()?;
        }
        p.version = VERSION;
        Ok(p)
    }

    /// Pretty-printed JSON. Imported projects are written in the current format.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("project is serializable")
    }

    /// Builds the validated [`Section`]: template geometry (errors as
    /// [`ProjectError::Section`]) with the `exposure` list applied, if any. Also validates
    /// optional mechanical inputs.
    pub fn section(&self) -> Result<Section, ProjectError> {
        let section = self.geometry()?;
        self.bar_rows(&section)?;
        Ok(section)
    }

    /// Places longitudinal bars from the bottom then top rows, in file order within each
    /// face. Bar positions are generated on demand. A thermal-only project has no bars.
    pub fn longitudinal_bars(&self) -> Result<impl Iterator<Item = Bar> + use<>, ProjectError> {
        let rows = self.bar_rows(&self.geometry()?)?;
        Ok(rows.into_iter().flat_map(PlacedRow::bars))
    }

    fn bar_rows(&self, section: &Section) -> Result<Vec<PlacedRow>, ProjectError> {
        let materials = self.materials.unwrap_or_default();
        materials.validate().map_err(ProjectError::Mechanical)?;
        if let Some(actions) = self.actions {
            actions.validate().map_err(ProjectError::Mechanical)?;
        }
        self.reinforcement.as_ref().map_or_else(
            || Ok(Vec::new()),
            |r| {
                r.layout(self.section, section, materials)
                    .map_err(ProjectError::Mechanical)
            },
        )
    }

    fn geometry(&self) -> Result<Section, ProjectError> {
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
    use crate::reinforcement::ReinforcementMaterial::{Gfrp, Steel};
    use crate::standards::frp::FrpModel;
    use Exposure::{Adiabatic, Ambient, Fire as F};
    use serde_json::{Value, json};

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
            version: VERSION,
            section,
            exposure,
            fire: Fire::Iso834,
            duration_min: 90,
            reinforcement: None,
            materials: None,
            actions: None,
            report: None,
        }
    }

    #[test]
    fn report_round_trips_without_changing_the_section() {
        let project = proj(Shape::Rect { b: 300.0, h: 500.0 }, None);
        let mut file = serde_json::json!(project);
        file["report"] = serde_json::json!({
            "identity":{"project":"P", "element":"V1", "author":"A", "notes":"ñ"},
            "minute": 0, "language":"es", "directions":"both",
            "annexes":["A","F"], "methods":["isotherm500","shear"],
            "pins":[{"kind":"point","x_mm":10.25,"y_mm":20,"color":3,"num":7}]
        });
        let saved = Project::from_json(&file.to_string()).unwrap();
        assert_eq!(saved.section().unwrap(), project.section().unwrap());
        assert_eq!(Project::from_json(&saved.to_json()).unwrap(), saved);
        for invalid in [
            serde_json::json!({"language":"fr"}),
            serde_json::json!({"identity":{"unexpected":1}}),
            serde_json::json!({"results":[]}),
            serde_json::json!({"pins":[{"kind":"bar","face":"top","row":0,"index":0,"color":6,"num":1}]}),
        ] {
            file["report"] = invalid;
            assert!(matches!(
                Project::from_json(&file.to_string()),
                Err(ProjectError::Json(_))
            ));
        }
        file["version"] = 1.into();
        file["report"] = serde_json::Value::Null;
        assert!(matches!(
            Project::from_json(&file.to_string()),
            Err(ProjectError::Json(_))
        ));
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
    const HYBRID: &str = include_str!("../../../docs/examples/hybrid-astm.json");

    #[test]
    fn v2_upgrade_makes_every_steel_material_explicit_and_preserves_report() {
        let input = include_str!("../../../docs/examples/reinforced-120.json");
        let p = Project::from_json(input).unwrap();
        assert_eq!(p.version, VERSION);
        assert!(p.report.is_some());
        let saved = json!(p);
        for key in ["bottom", "top"] {
            assert_eq!(
                saved["reinforcement"][key][0]["material"],
                json!({"type":"steel"})
            );
        }
        assert_eq!(
            saved["reinforcement"]["stirrups"]["material"],
            json!({"type":"steel"})
        );
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        assert!(
            p.longitudinal_bars()
                .unwrap()
                .all(|bar| bar.material == Steel {})
        );

        for key in ["bottom", "top", "stirrups"] {
            let mut file: Value = serde_json::from_str(input).unwrap();
            let entry = &mut file["reinforcement"][key];
            let entry = if key == "stirrups" {
                entry
            } else {
                &mut entry[0]
            };
            entry["material"] = Value::Null;
            assert!(matches!(
                Project::from_json(&file.to_string()),
                Err(ProjectError::Json(_))
            ));
        }
    }

    #[test]
    fn v3_preserves_materials_on_bars_and_stirrups() {
        let p = Project::from_json(HYBRID).unwrap();
        assert_eq!(p.fire, Fire::AstmE119);
        let bars: Vec<_> = p.longitudinal_bars().unwrap().map(|b| b.material).collect();
        let bottom = Gfrp {
            f_fu_mpa: 1000.0,
            e_f_mpa: 50000.0,
            t_g_c: Some(110.0),
            model: FrpModel::Saafi,
        };
        assert_eq!(bars, [bottom, bottom, bottom, Steel {}, Steel {}]);
        let stirrups = p.reinforcement.as_ref().unwrap().stirrups.unwrap();
        assert_eq!(stirrups.f_fb_mpa, Some(450.0));
        assert_eq!(
            stirrups.material,
            Gfrp {
                f_fu_mpa: 900.0,
                e_f_mpa: 48000.0,
                t_g_c: None,
                model: FrpModel::Bisby,
            }
        );
        let saved = json!(p);
        let material = &saved["reinforcement"]["stirrups"]["material"];
        assert_eq!(material["model"], "bisby");
        assert!(material.get("t_g_c").is_none());
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn bend_strength_is_optional_in_v3_and_specific_to_gfrp_stirrups() {
        let mut file: Value = serde_json::from_str(HYBRID).unwrap();
        file["reinforcement"]["stirrups"]
            .as_object_mut()
            .unwrap()
            .remove("f_fb_mpa");
        let old = Project::from_json(&file.to_string()).unwrap();
        old.section().unwrap();
        assert!(!old.to_json().contains("f_fb_mpa"));
        for (bend, steel) in [(0, false), (-1, false), (901, false), (450, true)] {
            let mut p = old.clone();
            let links = p.reinforcement.as_mut().unwrap().stirrups.as_mut().unwrap();
            links.f_fb_mpa = Some(f64::from(bend));
            if steel {
                links.material = Steel {};
            }
            let ProjectError::Mechanical(e) = p.section().unwrap_err() else {
                panic!("expected invalid bend strength");
            };
            assert_eq!(e.path, "reinforcement.stirrups.f_fb_mpa");
        }
    }

    #[test]
    fn v3_requires_strict_materials_on_every_row_and_stirrup() {
        let original: Value = serde_json::from_str(HYBRID).unwrap();
        for path in [
            "/reinforcement/bottom/0",
            "/reinforcement/top/0",
            "/reinforcement/stirrups",
        ] {
            let mut file = original.clone();
            file.pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("material");
            assert!(
                matches!(
                    Project::from_json(&file.to_string()),
                    Err(ProjectError::Json(_))
                ),
                "{path}"
            );
        }
        for invalid in [
            Value::Null,
            json!("steel"),
            json!(["steel"]),
            json!(["gfrp", 900, 48000, 110, "saafi"]),
            json!({}),
            json!({"type":"frp"}),
            json!({"type":"steel","model":"bisby"}),
            json!({"type":"steel","f_fu_mpa":900}),
            json!({"type":"gfrp","e_f_mpa":50000}),
            json!({"type":"gfrp","f_fu_mpa":1000}),
            json!({"type":"gfrp","f_fu_mpa":1000,"e_f_mpa":50000,"model":"other"}),
            json!({"type":"gfrp","f_fu_mpa":1000,"e_f_mpa":50000,"model":{"bisby":null}}),
            json!({"type":"gfrp","f_fu_mpa":1000,"e_f_mpa":50000,"typo":1}),
        ] {
            let mut file = original.clone();
            file["reinforcement"]["top"][0]["material"] = invalid.clone();
            assert!(
                matches!(
                    Project::from_json(&file.to_string()),
                    Err(ProjectError::Json(_))
                ),
                "{invalid}"
            );
        }
        let duplicate = HYBRID.replace(
            "\"type\": \"steel\"",
            "\"type\": \"steel\", \"type\": \"steel\"",
        );
        assert!(matches!(
            Project::from_json(&duplicate),
            Err(ProjectError::Json(_))
        ));
    }

    #[test]
    fn gfrp_validation_locates_the_invalid_property() {
        for (path, field, value, expected) in [
            (
                "/reinforcement/bottom/0/material",
                "f_fu_mpa",
                0,
                "reinforcement.bottom[0].material.f_fu_mpa",
            ),
            (
                "/reinforcement/stirrups/material",
                "e_f_mpa",
                -1,
                "reinforcement.stirrups.material.e_f_mpa",
            ),
        ] {
            let mut file: Value = serde_json::from_str(HYBRID).unwrap();
            file.pointer_mut(path).unwrap()[field] = value.into();
            let project = Project::from_json(&file.to_string()).unwrap();
            let ProjectError::Mechanical(e) = project.section().unwrap_err() else {
                panic!("expected invalid GFRP property");
            };
            assert_eq!(e.path, expected);
        }
    }

    const SX042A: &str = include_str!("../../../docs/examples/parametric-sx042a.json");

    #[test]
    fn v4_preserves_parametric_inputs_and_rebuilds_the_curve() {
        let mut file: Value = serde_json::from_str(SX042A).unwrap();
        for growth in [GrowthRate::Slow, GrowthRate::Medium, GrowthRate::Fast] {
            file["fire"]["parametric"]["growth"] = json!(growth);
            let p = Project::from_json(&file.to_string()).unwrap();
            let Fire::Parametric(fire) = p.fire else {
                panic!("expected parametric fire")
            };
            assert_eq!(fire.input().growth, growth);
            assert_eq!(
                p.fire.gas(),
                Gas::Parametric(Parametric::new(0.1024, 1234., 181.8, growth).unwrap())
            );
            assert_eq!(
                json!(p)["fire"],
                json!({"parametric": {
                    "o": 0.1024, "b": 1234.0, "q_td": 181.8, "growth": growth
                }})
            );
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        }
        for legacy in [
            TEE,
            include_str!("../../../docs/examples/reinforced.json"),
            HYBRID,
        ] {
            let upgraded = Project::from_json_up_to(legacy, 3).unwrap();
            assert_eq!(upgraded.version, 4);
            assert_eq!(Project::from_json(&upgraded.to_json()).unwrap(), upgraded);
        }
        assert_eq!(
            Project::from_json_up_to(SX042A, 3),
            Err(ProjectError::UnsupportedVersion(4))
        );
        for version in 1..=3 {
            file["version"] = json!(version);
            let err = Project::from_json(&file.to_string()).unwrap_err();
            assert!(
                err.to_string()
                    .contains("parametric fire requires project version 4")
            );
        }
    }

    #[test]
    fn v4_enforces_annex_a_limits_and_strict_inputs() {
        let mut file: Value = serde_json::from_str(SX042A).unwrap();
        for (key, lo, hi) in [("o", 0.02, 0.20), ("b", 100., 2200.), ("q_td", 50., 1000.)] {
            let original = file["fire"]["parametric"][key].clone();
            for value in [lo, hi] {
                file["fire"]["parametric"][key] = json!(value);
                Project::from_json(&file.to_string()).unwrap();
            }
            for value in [lo - 0.001, hi + 0.001] {
                file["fire"]["parametric"][key] = json!(value);
                assert!(Project::from_json(&file.to_string()).is_err());
            }
            file["fire"]["parametric"][key] = original;
        }
        let mut positional = file.clone();
        positional["fire"]["parametric"] = json!([0.1024, 1234, 181.8, "medium"]);
        for invalid in [
            positional.to_string(),
            SX042A.replace(r#""medium""#, r#"{"medium":null}"#),
            SX042A
                .replace("0.1024", "0.20")
                .replace("1234", "100")
                .replace("181.8", "50"),
            SX042A.replace("medium", "instant"),
            SX042A.replace(r#", "growth": "medium""#, ""),
            SX042A.replace(r#""o":"#, r#""extra": 1, "o":"#),
            SX042A.replace(r#""o":"#, r#""o": 0.1, "o":"#),
            SX042A.replace(r#""parametric""#, r#""unknown""#),
        ] {
            assert!(
                matches!(Project::from_json(&invalid), Err(ProjectError::Json(_))),
                "{invalid}"
            );
        }
    }

    #[test]
    fn astm_e119_requires_v3() {
        for version in [1, 2] {
            let mut file: serde_json::Value = serde_json::from_str(TEE).unwrap();
            file["version"] = version.into();
            file["fire"] = "astm_e119".into();
            assert!(matches!(
                Project::from_json(&file.to_string()),
                Err(ProjectError::Json(_))
            ));
        }
        let mut p = Project::from_json(TEE).unwrap();
        p.fire = Fire::AstmE119;
        assert!(p.to_json().contains("\"astm_e119\""));
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn fire_selection_changes_only_the_exposed_gas_curve() {
        use crate::thermal2d::Boundary;

        let mut p = proj(Shape::Slab { h: 200.0 }, None);
        let section = p.section().unwrap();
        let initial = section.boundaries_for(p.fire.gas());
        assert_eq!(initial, section.boundaries());
        p.fire = Fire::AstmE119;
        let astm = section.boundaries_for(p.fire.gas());
        assert_eq!(astm.len(), 2);
        assert_eq!(astm[1], initial[1]);
        let Boundary::Convection { h, emissivity, gas } = astm[0].1 else {
            panic!("expected convection on the exposed slab face");
        };
        assert_eq!((h, emissivity), (25.0, 0.7));
        assert_eq!(gas.temperature(60.0 * 60.0), 927.0);
    }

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
            Project::from_json(r#"{"version":5,"nonsense":true}"#),
            Err(ProjectError::UnsupportedVersion(5))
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
        assert_eq!(p.version, VERSION);
        assert_eq!(p.longitudinal_bars().unwrap().count(), 0);
        assert_eq!(
            p.section().unwrap(),
            Section::tee(0.48, 0.16, 0.16, 0.48).unwrap()
        );
    }

    #[test]
    fn strut_angle_uses_recommended_ec2_limits() {
        let json = TEE.replace(
            "\"version\":1",
            r#""version":2,"reinforcement":{"stirrups":{
                "diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":25}}"#,
        );
        let angle = |p: &Project| {
            p.reinforcement
                .as_ref()
                .unwrap()
                .stirrups
                .unwrap()
                .theta_deg
        };
        assert_eq!(angle(&Project::from_json(&json).unwrap()), 45.0);
        let with_angle = |theta: f64| {
            Project::from_json(
                &json.replace("\"legs\":2", &format!("\"legs\":2,\"theta_deg\":{theta}")),
            )
            .unwrap()
        };
        for theta in [21.80140948635181, 30.0, 45.0] {
            let p = with_angle(theta);
            p.section().unwrap();
            assert!((angle(&Project::from_json(&p.to_json()).unwrap()) - theta).abs() < 1e-12);
        }
        for theta in [-135.0, 0.0, 21.8, 45.001, 225.0] {
            let ProjectError::Mechanical(e) = with_angle(theta).section().unwrap_err() else {
                panic!("expected an invalid strut angle");
            };
            assert_eq!(e.path, "reinforcement.stirrups.theta_deg");
        }
    }

    #[test]
    fn mechanical_inputs_round_trip_and_keep_nested_schema_strict() {
        let json = TEE.replace(
            "\"version\":1",
            r#""version":2,
            "reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":35}],
                "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":25}},
            "materials":{"f_ck_mpa":25,"aggregate":"calcareous","steel":"cold_worked"},
            "actions":{"m_ed_fi_knm":-60}"#,
        );
        let p = Project::from_json(&json).unwrap();
        assert!(p.section().is_ok());
        assert_eq!(p.longitudinal_bars().unwrap().count(), 3);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        assert!(matches!(
            Project::from_json(&json.replace("\"n\":3", "\"n\":3,\"extra\":0")),
            Err(ProjectError::Json(_))
        ));
        assert!(matches!(
            Project::from_json(&json.replace("\"version\":2", "\"version\":1")),
            Err(ProjectError::Json(_))
        ));
        let invalid_shear = json.replace(
            "\"m_ed_fi_knm\":-60",
            "\"m_ed_fi_knm\":-60,\"v_ed_fi_kn\":-2",
        );
        let ProjectError::Mechanical(e) = Project::from_json(&invalid_shear)
            .unwrap()
            .section()
            .unwrap_err()
        else {
            panic!("expected an invalid design action");
        };
        assert_eq!(e.path, "actions.v_ed_fi_kn");
    }
}
