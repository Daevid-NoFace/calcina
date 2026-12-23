//! Project input and layout for steel and GFRP reinforcement.

use crate::project::Shape;
use crate::section::{Edge, SLAB_STRIP, Section, Template};
use crate::standards::ec2_2004::{Aggregate, SteelType};
use crate::standards::frp::FrpModel;
use serde::de::{IntoDeserializer, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

const MM: f64 = 0.001;
/// Round-off tolerance used in section fit and spacing checks [m].
const TOL: f64 = 1e-12;

/// Mechanical material properties as stored in the project file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Materials {
    /// Characteristic cylinder compressive strength of concrete [MPa].
    pub f_ck_mpa: f64,
    /// Concrete aggregate type.
    pub aggregate: Aggregate,
    /// Maximum aggregate size for the clear spacing check [mm].
    pub max_aggregate_mm: f64,
    /// Characteristic yield strength of reinforcing steel [MPa].
    pub f_yk_mpa: f64,
    /// Reinforcing steel manufacturing process.
    pub steel: SteelType,
}

impl Default for Materials {
    fn default() -> Self {
        Self {
            f_ck_mpa: 30.0,
            aggregate: Aggregate::Siliceous,
            max_aggregate_mm: 20.0,
            f_yk_mpa: 500.0,
            steel: SteelType::HotRolled,
        }
    }
}

impl Materials {
    pub(crate) fn validate(self) -> Result<(), MechanicalInputError> {
        if !(20.0..=50.0).contains(&self.f_ck_mpa) {
            return Err(MechanicalInputError::new(
                "materials.f_ck_mpa",
                InputErrorKind::ConcreteStrength,
            ));
        }
        check(
            "materials.max_aggregate_mm",
            positive(self.max_aggregate_mm),
        )?;
        check("materials.f_yk_mpa", positive(self.f_yk_mpa))
    }
}

/// Optional design actions in the fire situation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actions {
    /// Bending moment, positive for bottom tension [kN·m].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub m_ed_fi_knm: Option<f64>,
    /// Shear force magnitude [kN].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v_ed_fi_kn: Option<f64>,
}

impl Actions {
    pub(crate) fn validate(self) -> Result<(), MechanicalInputError> {
        check(
            "actions.m_ed_fi_knm",
            self.m_ed_fi_knm.is_none_or(f64::is_finite),
        )?;
        check(
            "actions.v_ed_fi_kn",
            self.v_ed_fi_kn.is_none_or(|v| v.is_finite() && v >= 0.0),
        )
    }
}

/// Material of one longitudinal row or a set of stirrups.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReinforcementMaterial {
    /// Steel uses the project's [`Materials`]. The empty struct rejects extra properties.
    Steel {},
    /// Glass fibre reinforced polymer with properties at 20 °C.
    Gfrp {
        /// Design tensile strength at 20 °C, supplied after any environmental reduction [MPa].
        f_fu_mpa: f64,
        /// Tensile elastic modulus [MPa].
        e_f_mpa: f64,
        /// Glass transition temperature [°C], when known.
        #[serde(skip_serializing_if = "Option::is_none")]
        t_g_c: Option<f64>,
        /// Temperature reduction law. Defaults to Bisby.
        #[serde(default, deserialize_with = "model_name")]
        model: FrpModel,
    },
}

// Serde also accepts enum values as positional arrays, e.g. ["steel"].
// Require a JSON object and pass its entries through without losing duplicate keys.
fn material_object<'de, D: Deserializer<'de>>(d: D) -> Result<ReinforcementMaterial, D::Error> {
    struct Object;

    impl<'de> Visitor<'de> for Object {
        type Value = ReinforcementMaterial;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a material object with a type field")
        }

        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
            ReinforcementMaterial::deserialize(MapAccessDeserializer::new(map))
        }
    }

    d.deserialize_map(Object)
}

// Only string names are valid in project files, including for unit variants.
fn model_name<'de, D: Deserializer<'de>>(d: D) -> Result<FrpModel, D::Error> {
    FrpModel::deserialize(String::deserialize(d)?.into_deserializer())
}

impl ReinforcementMaterial {
    fn validate(self, path: impl Fn() -> String) -> Result<(), MechanicalInputError> {
        if let Self::Gfrp {
            f_fu_mpa,
            e_f_mpa,
            t_g_c,
            ..
        } = self
        {
            for (field, valid) in [
                ("f_fu_mpa", positive(f_fu_mpa)),
                ("e_f_mpa", positive(e_f_mpa)),
                ("t_g_c", t_g_c.is_none_or(f64::is_finite)),
            ] {
                if !valid {
                    return Err(MechanicalInputError::new(
                        format!("{}.material.{field}", path()),
                        InputErrorKind::InvalidValue,
                    ));
                }
            }
        }
        Ok(())
    }
}

/// One row of longitudinal bars.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarRow {
    /// Material shared by all bars in this row.
    #[serde(deserialize_with = "material_object")]
    pub material: ReinforcementMaterial,
    /// Number of bars.
    pub n: u32,
    /// Bar diameter [mm].
    pub diameter_mm: f64,
    /// Axis distance from the bottom or top face, also used at the sides [mm].
    pub a_mm: f64,
}

/// Repeated transverse reinforcement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stirrups {
    /// Material shared by the stirrups.
    #[serde(deserialize_with = "material_object")]
    pub material: ReinforcementMaterial,
    /// Design strength of the GFRP bend at 20 °C [MPa], required for GFRP shear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f_fb_mpa: Option<f64>,
    /// Stirrup diameter [mm].
    pub diameter_mm: f64,
    /// Longitudinal spacing [mm].
    pub spacing_mm: f64,
    /// Number of vertical legs per stirrup.
    pub legs: u32,
    /// Clear concrete cover to the outside of the stirrup [mm].
    pub cover_mm: f64,
    /// Compression strut angle to the longitudinal axis [°].
    #[serde(default = "default_theta_deg")]
    pub theta_deg: f64,
}

pub(crate) fn default_theta_deg() -> f64 {
    45.0
}

/// Longitudinal and transverse reinforcement as stored in the project file.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reinforcement {
    /// Rows measured from the bottom face.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bottom: Vec<BarRow>,
    /// Rows measured from the top face.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub top: Vec<BarRow>,
    /// Repeated stirrups, when specified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stirrups: Option<Stirrups>,
}

/// A longitudinal bar in the mechanical section coordinate system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// Material inherited from the parent row.
    pub material: ReinforcementMaterial,
    /// Cross-section centre coordinates [m].
    pub xy: [f64; 2],
    /// Diameter [m].
    pub diameter: f64,
    /// Centre coordinates for interpolation on the thermal mesh [m].
    pub thermal_xy: [f64; 2],
}

/// Reason why a mechanical input failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputErrorKind {
    /// The value is not in the supported range.
    InvalidValue,
    /// The supported concrete strength range is 20–50 MPa.
    ConcreteStrength,
    /// The reinforcement does not fit inside the concrete.
    OutsideSection,
    /// The clear distance between bars or layers is too small.
    ClearSpacing,
}

impl fmt::Display for InputErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidValue => "value is outside the supported range",
            Self::ConcreteStrength => "f_ck must be between 20 and 50 MPa",
            Self::OutsideSection => "reinforcement does not fit inside the section",
            Self::ClearSpacing => "clear spacing is below the minimum (EN 1992-1-1:2004 §8.2)",
        })
    }
}

/// A mechanical input error with its location in the project JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechanicalInputError {
    /// Input path with zero-based row indices.
    pub path: String,
    /// What failed at that path.
    pub kind: InputErrorKind,
}

impl MechanicalInputError {
    fn new(path: impl Into<String>, kind: InputErrorKind) -> Self {
        Self {
            path: path.into(),
            kind,
        }
    }
}

impl fmt::Display for MechanicalInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.kind)
    }
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

fn check(path: impl Into<String>, valid: bool) -> Result<(), MechanicalInputError> {
    if valid {
        Ok(())
    } else {
        Err(MechanicalInputError::new(
            path,
            InputErrorKind::InvalidValue,
        ))
    }
}

/// Validated row geometry [m], kept compact so validation does not allocate per bar.
pub(crate) struct PlacedRow {
    material: ReinforcementMaterial,
    first: f64,
    last: f64,
    y: f64,
    diameter: f64,
    n: u32,
    slab: bool,
}

impl PlacedRow {
    pub(crate) fn bars(self) -> impl Iterator<Item = Bar> {
        (0..self.n).map(move |i| {
            let k = f64::from(i) / f64::from((self.n - 1).max(1));
            let x = self.first + k * (self.last - self.first);
            Bar {
                material: self.material,
                xy: [x, self.y],
                diameter: self.diameter,
                thermal_xy: [if self.slab { SLAB_STRIP / 2.0 } else { x }, self.y],
            }
        })
    }
}

/// EN 1992-1-1:2004 §8.2, with the recommended values of k1 = 1 and k2 = 5 mm [m].
fn clear_spacing(diameter: f64, aggregate_mm: f64) -> f64 {
    diameter.max((aggregate_mm + 5.0).max(20.0) * MM)
}

impl Reinforcement {
    /// Whether a row or the stirrups require GFRP mechanics.
    pub(crate) fn has_gfrp(&self) -> bool {
        self.bottom
            .iter()
            .chain(&self.top)
            .map(|row| row.material)
            .chain(self.stirrups.map(|s| s.material))
            .any(|m| matches!(m, ReinforcementMaterial::Gfrp { .. }))
    }

    pub(crate) fn layout(
        &self,
        shape: Shape,
        section: &Section,
        materials: Materials,
    ) -> Result<Vec<PlacedRow>, MechanicalInputError> {
        // Mechanical slab resistance is per metre width. The thermal model is a 10 mm strip.
        let slab = if let Shape::Slab { h } = shape {
            Some(
                Template::Rect {
                    b: 1.0,
                    h: h / 1000.0,
                }
                .edges()
                .expect("validated slab"),
            )
        } else {
            None
        };
        let outline = slab.as_deref().unwrap_or(section.edges());
        let extent = |axis| {
            outline
                .iter()
                .map(|edge| edge.start[axis])
                .fold(0.0, f64::max)
        };
        let (width, height) = (extent(0), extent(1));
        let (bottom, top, web) = match shape {
            Shape::Tee { bw, bf, .. } => (bw / 1000.0, bf / 1000.0, bw / 1000.0),
            Shape::IBeam { bw, bft, .. } => (bw / 1000.0, bft / 1000.0, bw / 1000.0),
            _ => (width, width, width),
        };
        if let Some(s) = self.stirrups {
            s.material.validate(|| "reinforcement.stirrups".into())?;
            if let Some(bend) = s.f_fb_mpa {
                check(
                    "reinforcement.stirrups.f_fb_mpa",
                    matches!(s.material, ReinforcementMaterial::Gfrp { f_fu_mpa, .. }
                        if positive(bend) && bend <= f_fu_mpa),
                )?;
            }
            check(
                "reinforcement.stirrups.diameter_mm",
                positive(s.diameter_mm),
            )?;
            check("reinforcement.stirrups.spacing_mm", positive(s.spacing_mm))?;
            check("reinforcement.stirrups.legs", s.legs >= 2)?;
            check("reinforcement.stirrups.cover_mm", positive(s.cover_mm))?;
            // EN 1992-1-1:2004 (6.7N): 1 ≤ cot θ ≤ 2.5. Compare in degrees
            // to reject periodic aliases and include both endpoints.
            check(
                "reinforcement.stirrups.theta_deg",
                (0.4_f64.atan().to_degrees()..=45.0).contains(&s.theta_deg),
            )?;
            let cover = s.cover_mm * MM;
            let diameter = s.diameter_mm * MM;
            if 2.0 * (cover + diameter) >= height
                || 2.0 * cover + f64::from(s.legs) * diameter >= web
            {
                return Err(MechanicalInputError::new(
                    "reinforcement.stirrups",
                    InputErrorKind::OutsideSection,
                ));
            }
        }

        let mut rows = Vec::new();
        for (face, specs, useful_width) in
            [("bottom", &self.bottom, bottom), ("top", &self.top, top)]
        {
            for (i, spec) in specs.iter().enumerate() {
                let path = || format!("reinforcement.{face}[{i}]");
                spec.material.validate(path)?;
                // Format the field path only when reporting an error.
                for (field, valid) in [
                    ("n", spec.n > 0),
                    ("diameter_mm", positive(spec.diameter_mm)),
                    ("a_mm", positive(spec.a_mm)),
                ] {
                    if !valid {
                        return Err(MechanicalInputError::new(
                            format!("{}.{field}", path()),
                            InputErrorKind::InvalidValue,
                        ));
                    }
                }
                let a = spec.a_mm * MM;
                let half_span = if spec.n == 1 {
                    0.0
                } else {
                    useful_width / 2.0 - a
                };
                let row = PlacedRow {
                    material: spec.material,
                    first: width / 2.0 - half_span,
                    last: width / 2.0 + half_span,
                    y: if face == "bottom" { a } else { height - a },
                    diameter: spec.diameter_mm * MM,
                    n: spec.n,
                    slab: slab.is_some(),
                };
                if half_span < 0.0 || !fits(outline, &row) {
                    return Err(MechanicalInputError::new(
                        path(),
                        InputErrorKind::OutsideSection,
                    ));
                }
                if row.n > 1 {
                    let pitch = (row.last - row.first) / f64::from(row.n - 1);
                    if pitch - row.diameter + TOL
                        < clear_spacing(row.diameter, materials.max_aggregate_mm)
                    {
                        return Err(MechanicalInputError::new(
                            path(),
                            InputErrorKind::ClearSpacing,
                        ));
                    }
                }
                rows.push((row, face, i));
            }
        }

        // Check adjacent layers in elevation without changing the project's row order.
        let mut by_height: Vec<_> = rows.iter().collect();
        by_height.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        for pair in by_height.windows(2) {
            let (lower, upper) = (&pair[0].0, &pair[1].0);
            let clear = upper.y - lower.y - (upper.diameter / 2.0 + lower.diameter / 2.0);
            if clear + TOL
                < clear_spacing(
                    upper.diameter.max(lower.diameter),
                    materials.max_aggregate_mm,
                )
            {
                let (_, face, i) = pair[1];
                return Err(MechanicalInputError::new(
                    format!("reinforcement.{face}[{i}]"),
                    InputErrorKind::ClearSpacing,
                ));
            }
        }
        Ok(rows.into_iter().map(|(row, _, _)| row).collect())
    }
}

/// Check the entire bar cross section. The supported templates have connected horizontal
/// slices, so the two extreme bars bound the occupied part of a row.
fn fits(outline: &[Edge], row: &PlacedRow) -> bool {
    let mut inside = false;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let ([x1, y1], [x2, y2]) = (a.start, b.start);
        if (y1 > row.y) != (y2 > row.y) && x1 > row.first {
            inside = !inside;
        }
        let dx = (x1.min(x2) - row.last).max(row.first - x1.max(x2)).max(0.0);
        let dy = (y1.min(y2) - row.y).max(row.y - y1.max(y2)).max(0.0);
        let distance = dx.hypot(dy);
        if distance == 0.0 || distance + TOL < row.diameter / 2.0 {
            return false;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Fire, Project, ProjectError, VERSION};

    fn row(n: u32, a_mm: f64) -> BarRow {
        BarRow {
            material: ReinforcementMaterial::Steel {},
            n,
            a_mm,
            diameter_mm: 16.0,
        }
    }

    fn project(section: Shape, bottom: Vec<BarRow>, top: Vec<BarRow>) -> Project {
        Project {
            version: VERSION,
            section,
            exposure: None,
            fire: Fire::Iso834,
            duration_min: 60,
            reinforcement: Some(Reinforcement {
                bottom,
                top,
                stirrups: None,
            }),
            materials: None,
            actions: None,
            report: None,
        }
    }

    fn close([x, y]: [f64; 2], [want_x, want_y]: [f64; 2]) {
        assert!((x - want_x).abs() < TOL && (y - want_y).abs() < TOL);
    }

    fn check_error(p: &Project, kind: InputErrorKind, path: &str) {
        assert_eq!(
            p.section(),
            Err(ProjectError::Mechanical(MechanicalInputError::new(
                path, kind
            )))
        );
    }

    #[test]
    fn i_beam_uses_centred_web_for_bottom_rows_and_flange_for_top() {
        let p = project(
            Shape::IBeam {
                bft: 400.0,
                hft: 120.0,
                bw: 160.0,
                bfb: 450.0,
                hfb: 150.0,
                h: 700.0,
            },
            vec![row(2, 35.0), row(1, 80.0)],
            vec![row(2, 35.0)],
        );
        let expected = [
            [0.180, 0.035],
            [0.270, 0.035],
            [0.225, 0.080],
            [0.060, 0.665],
            [0.390, 0.665],
        ];
        let bars: Vec<_> = p.longitudinal_bars().unwrap().collect();
        assert_eq!(bars.len(), expected.len());
        for (bar, xy) in bars.iter().zip(expected) {
            close(bar.xy, xy);
            close(bar.thermal_xy, xy);
            assert!((bar.diameter - 0.016).abs() < TOL);
        }
    }

    #[test]
    fn slab_bars_use_a_metre_width_and_sample_the_strip_centre() {
        let p = project(Shape::Slab { h: 200.0 }, vec![row(3, 35.0)], vec![]);
        let bars: Vec<_> = p.longitudinal_bars().unwrap().collect();
        for (bar, x) in bars.iter().zip([0.035, 0.5, 0.965]) {
            close(bar.xy, [x, 0.035]);
            close(bar.thermal_xy, [SLAB_STRIP / 2.0, 0.035]);
        }
        assert_eq!(bars.len(), 3);
    }

    #[test]
    fn checks_concrete_clearance_at_reentrant_corners() {
        // The top-row centres are in the flange, but their disks cross its underside.
        let p = project(
            Shape::Tee {
                bf: 400.0,
                hf: 80.0,
                bw: 160.0,
                h: 500.0,
            },
            vec![],
            vec![row(2, 75.0)],
        );
        check_error(&p, InputErrorKind::OutsideSection, "reinforcement.top[0]");
    }

    #[test]
    fn checks_clear_spacing_within_and_between_rows() {
        let mut p = project(
            Shape::Rect { b: 152.0, h: 120.0 },
            vec![row(3, 35.0)],
            vec![row(3, 44.0)],
        );
        // Bottom pitch and vertical distance are both 41 mm: 25 mm clear.
        // First move the top row to a single bar to isolate the vertical threshold.
        p.reinforcement.as_mut().unwrap().top[0].n = 1;
        assert!(p.section().is_ok());
        p.materials = Some(Materials {
            max_aggregate_mm: 21.0,
            ..Materials::default()
        });
        check_error(&p, InputErrorKind::ClearSpacing, "reinforcement.bottom[0]");
        p.materials = None;
        p.reinforcement.as_mut().unwrap().top[0].a_mm = 44.1;
        check_error(&p, InputErrorKind::ClearSpacing, "reinforcement.top[0]");
    }
}
