//! Shared mechanical results for the CLI and WASM, independent of thermal storage.

use super::{
    Bending, Field,
    anchorage::{Anchorage, AnchorageSeries, EndFields},
    comparison::{AciChecks, Variant},
    isotherm500::{BendingTrace, InputError, Isotherm500, ResistancePoint, ResistanceSeries},
    shear::{Shear, ShearPoint, ShearSeries, ShearTrace},
    zones::ZoneMethod,
};
use crate::{mesh::Mesh, project::Project};
use serde::{Deserialize, Serialize};

/// Curves from minute zero through the project duration.
#[derive(Serialize)]
pub struct Check {
    /// Annex B.1 bending resistances [N·m].
    pub isotherm500: ResistanceSeries,
    /// Annex B.2 bending resistances [N·m].
    pub zones: Option<ResistanceSeries>,
    /// Reason for an unavailable Annex B.2 result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zones_error: Option<&'static str>,
    /// Annex D shear resistances [N] and leg temperatures [°C].
    pub shear: ShearSeries,
    /// Current longitudinal temperatures [°C], indexed by minute then project bar order.
    pub bar_temperatures_c: Vec<Vec<f64>>,
}

/// Clause-linked results for a selected minute.
#[derive(Serialize)]
pub struct Trace {
    /// Time since the start of the fire [min].
    pub minute: usize,
    /// Annex B.1, sagging then hogging.
    pub isotherm500: [BendingTrace; 2],
    /// Annex B.2, sagging then hogging.
    pub zones: Option<[BendingTrace; 2]>,
    /// Reason for an unavailable Annex B.2 result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zones_error: Option<&'static str>,
    /// Annex D, including each direction required by the moment.
    pub shear: ShearTrace,
}

/// Prepared EC2 steel checks. Use [`Analysis`] for automatic method selection.
pub struct Mechanics<'mesh> {
    isotherm: Isotherm500<'mesh>,
    zones: Option<ZoneMethod<'mesh>>,
    shear: Shear<'mesh>,
    bars: BarSamples<'mesh>,
}

/// Longitudinal bar locations for temperature output. It reports the current
/// temperature, which under a cooling fire may differ from the one that governs.
struct BarSamples<'mesh> {
    mesh: &'mesh Mesh,
    samples: Vec<(usize, [f64; 3])>,
}

impl<'mesh> BarSamples<'mesh> {
    fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let samples = project
            .longitudinal_bars()
            .map_err(InputError::Project)?
            .enumerate()
            .map(|(bar, geometry)| {
                let [x, y] = geometry.thermal_xy;
                mesh.locate(x, y).ok_or(InputError::BarOutsideMesh { bar })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { mesh, samples })
    }

    fn temperatures(&self, frames: &[impl AsRef<[f64]>]) -> Vec<Vec<f64>> {
        frames
            .iter()
            .map(|frame| {
                self.samples
                    .iter()
                    .map(|&(triangle, weights)| self.mesh.eval(frame.as_ref(), triangle, weights))
                    .collect()
            })
            .collect()
    }
}

impl<'mesh> Mechanics<'mesh> {
    /// Validate inputs and locate the longitudinal bars for temperature output.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        Ok(Self {
            isotherm: Isotherm500::new(project, mesh)?,
            zones: match ZoneMethod::new(project, mesh) {
                Ok(zones) => Some(zones),
                Err(InputError::ZonesStandardFireOnly) => None,
                Err(error) => return Err(error),
            },
            shear: Shear::new(project, mesh)?,
            bars: BarSamples::new(project, mesh)?,
        })
    }

    fn zones_error(&self) -> Option<&'static str> {
        self.zones.is_none().then_some("zones_standard_fire_only")
    }

    /// Evaluate a single frame [°C] for streaming output without storing past frames.
    pub fn point<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<(ResistancePoint, Option<ResistancePoint>, ShearPoint), InputError> {
        let t = t.into();
        Ok((
            self.isotherm.point(minute, t)?,
            self.zones
                .as_ref()
                .map(|z| z.point(minute, t))
                .transpose()?,
            self.shear.point(minute, t)?,
        ))
    }

    /// Compute complete curves from per-minute nodal temperatures [°C].
    pub fn check(&self, frames: &[impl AsRef<[f64]>]) -> Result<Check, InputError> {
        Ok(Check {
            isotherm500: self.isotherm.series(frames)?,
            zones: self.zones.as_ref().map(|z| z.series(frames)).transpose()?,
            zones_error: self.zones_error(),
            shear: self.shear.series(frames)?,
            bar_temperatures_c: self.bars.temperatures(frames),
        })
    }

    /// Compute only the requested minute [min] from its nodal temperatures [°C].
    pub fn trace<'a>(&self, minute: usize, t: impl Into<Field<'a>>) -> Result<Trace, InputError> {
        use Bending::{Hogging, Sagging};
        let t = t.into();
        Ok(Trace {
            minute,
            isotherm500: [
                self.isotherm.trace(minute, t, Sagging)?,
                self.isotherm.trace(minute, t, Hogging)?,
            ],
            zones: match &self.zones {
                Some(z) => Some([z.trace(minute, t, Sagging)?, z.trace(minute, t, Hogging)?]),
                None => None,
            },
            zones_error: self.zones_error(),
            shear: self.shear.trace(minute, t)?,
        })
    }
}

/// Mechanical output selected from the reinforcement, prepared on the span mesh.
pub struct Analysis<'mesh>(Prepared<'mesh>);

// One value per analysis, so the size gap costs nothing.
#[allow(clippy::large_enum_variant)]
enum Prepared<'mesh> {
    Steel(Mechanics<'mesh>),
    Aci {
        checks: AciChecks<'mesh>,
        bars: BarSamples<'mesh>,
        anchorage: AnchorageSeries,
    },
}

/// Streamed resistances at one minute. Zones apply to steel only.
pub struct Minute {
    /// EC2 isotherm or ACI bending [N·m].
    pub flexure: ResistancePoint,
    /// EC2 zone bending [N·m].
    pub zones: Option<ResistancePoint>,
    /// Shear [N], absent for GFRP links without a design bend strength.
    pub shear: Option<ShearPoint>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Ends {
    /// Nodal temperatures at the start [°C], indexed by minute from zero.
    start: Option<Vec<Option<Vec<f64>>>>,
    /// Nodal temperatures at the end [°C], indexed by minute from zero.
    end: Option<Vec<Option<Vec<f64>>>>,
}

impl Ends {
    fn evaluate(&self, project: &Project, mesh: &Mesh) -> Result<AnchorageSeries, InputError> {
        let count = project.duration_min as usize + 1;
        for fields in [&self.start, &self.end].into_iter().flatten() {
            if fields.len() != count {
                return Err(InputError::FrameCount);
            }
        }
        let frames: Vec<_> = (0..count)
            .map(|minute| EndFields {
                start: self.start.as_ref().and_then(|v| v[minute].as_deref()),
                end: self.end.as_ref().and_then(|v| v[minute].as_deref()),
            })
            .collect();
        Anchorage::new(project, mesh)?.series(&frames)
    }
}

impl<'mesh> Analysis<'mesh> {
    /// Select EC2 or ACI. Validate optional end fields [°C] before the solve.
    pub fn new(
        project: &Project,
        mesh: &'mesh Mesh,
        end_fields_json: Option<&str>,
    ) -> Result<Self, String> {
        if project.reinforcement.as_ref().is_some_and(|r| r.has_gfrp()) {
            let checks = AciChecks::new(project, mesh).map_err(|e| e.to_string())?;
            let ends: Ends = end_fields_json
                .map(serde_json::from_str)
                .transpose()
                .map_err(|e| format!("invalid end fields: {e}"))?
                .unwrap_or_default();
            let anchorage = ends.evaluate(project, mesh).map_err(|e| e.to_string())?;
            let bars = BarSamples::new(project, mesh).map_err(|e| e.to_string())?;
            Ok(Self(Prepared::Aci {
                checks,
                bars,
                anchorage,
            }))
        } else {
            if end_fields_json.is_some() {
                return Err("anchorage fields require longitudinal GFRP".into());
            }
            Mechanics::new(project, mesh)
                .map(|m| Self(Prepared::Steel(m)))
                .map_err(|e| e.to_string())
        }
    }

    /// Whether this analysis reports ACI nominal resistances.
    pub fn is_aci(&self) -> bool {
        matches!(self.0, Prepared::Aci { .. })
    }

    /// Evaluate a single span temperature frame [°C] for streaming CSV.
    pub fn point<'a>(&self, minute: usize, t: impl Into<Field<'a>>) -> Result<Minute, InputError> {
        let t = t.into();
        match &self.0 {
            Prepared::Steel(method) => {
                let (flexure, zones, shear) = method.point(minute, t)?;
                Ok(Minute {
                    flexure,
                    zones,
                    shear: Some(shear),
                })
            }
            Prepared::Aci { checks, .. } => Ok(Minute {
                flexure: checks.flexure.point(minute, t)?,
                zones: None,
                shear: checks
                    .shear
                    .as_ref()
                    .map(|s| s.point(minute, t))
                    .transpose()?,
            }),
        }
    }

    /// Complete curves and bar temperatures [°C]. Preserve the steel JSON schema.
    pub fn check(&self, frames: &[impl AsRef<[f64]>]) -> Result<impl Serialize, InputError> {
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Results<'a> {
            Steel(Check),
            Aci {
                #[serde(flatten)]
                variant: Variant,
                /// Current longitudinal temperatures [°C] in project bar order.
                bar_temperatures_c: Vec<Vec<f64>>,
                anchorage: &'a AnchorageSeries,
            },
        }
        Ok(match &self.0 {
            Prepared::Steel(method) => Results::Steel(method.check(frames)?),
            Prepared::Aci {
                checks,
                bars,
                anchorage,
            } => Results::Aci {
                variant: checks.series(frames)?,
                bar_temperatures_c: bars.temperatures(frames),
                anchorage,
            },
        })
    }

    /// Clause-linked JSON trace for one minute [min], sagging then hogging.
    pub fn trace<'a>(
        &self,
        minute: usize,
        t: impl Into<Field<'a>>,
    ) -> Result<impl Serialize, InputError> {
        let t = t.into();
        #[derive(Serialize)]
        struct AciTrace {
            /// Time since the start of the fire [min].
            minute: usize,
            aci: [BendingTrace; 2],
            shear: Option<ShearTrace>,
            #[serde(skip_serializing_if = "Option::is_none")]
            shear_error: Option<&'static str>,
        }
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Traces {
            Steel(Box<Trace>),
            Aci(Box<AciTrace>),
        }
        Ok(match &self.0 {
            Prepared::Steel(method) => Traces::Steel(Box::new(method.trace(minute, t)?)),
            Prepared::Aci { checks, .. } => Traces::Aci(Box::new(AciTrace {
                minute,
                aci: [
                    checks.flexure.trace(minute, t, Bending::Sagging)?,
                    checks.flexure.trace(minute, t, Bending::Hogging)?,
                ],
                shear: checks
                    .shear
                    .as_ref()
                    .map(|s| s.trace(minute, t))
                    .transpose()?,
                shear_error: checks.shear.is_none().then_some("missing_bend_strength"),
            })),
        })
    }
}
