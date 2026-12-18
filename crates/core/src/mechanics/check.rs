//! Shared mechanical results for the CLI and WASM, independent of thermal storage.

use super::{
    Bending,
    isotherm500::{BendingTrace, InputError, Isotherm500, ResistancePoint, ResistanceSeries},
    shear::{Shear, ShearPoint, ShearSeries, ShearTrace},
    zones::ZoneMethod,
};
use crate::{mesh::Mesh, project::Project};
use serde::Serialize;

/// Curves from minute zero through the project duration.
#[derive(Serialize)]
pub struct Check {
    /// Annex B.1 bending resistances [N·m].
    pub isotherm500: ResistanceSeries,
    /// Annex B.2 bending resistances [N·m].
    pub zones: ResistanceSeries,
    /// Annex D shear resistances [N] and leg temperatures [°C].
    pub shear: ShearSeries,
    /// Longitudinal temperatures [°C], indexed by minute then project bar order.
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
    pub zones: [BendingTrace; 2],
    /// Annex D, including each direction required by the moment.
    pub shear: ShearTrace,
}

/// Prepared checks for a project and the mesh used to generate its frames.
pub struct Mechanics<'mesh> {
    isotherm: Isotherm500<'mesh>,
    zones: ZoneMethod<'mesh>,
    shear: Shear<'mesh>,
    mesh: &'mesh Mesh,
    samples: Vec<(usize, [f64; 3])>,
}

impl<'mesh> Mechanics<'mesh> {
    /// Validate inputs and locate the longitudinal bars for temperature output.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let isotherm = Isotherm500::new(project, mesh)?;
        let samples = project
            .longitudinal_bars()
            .map_err(InputError::Project)?
            .enumerate()
            .map(|(bar, geometry)| {
                let [x, y] = geometry.thermal_xy;
                mesh.locate(x, y).ok_or(InputError::BarOutsideMesh { bar })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            isotherm,
            zones: ZoneMethod::new(project, mesh)?,
            shear: Shear::new(project, mesh)?,
            mesh,
            samples,
        })
    }

    /// Evaluate a single frame [°C] for streaming output without storing past frames.
    pub fn point(
        &self,
        minute: usize,
        t: &[f64],
    ) -> Result<(ResistancePoint, ResistancePoint, ShearPoint), InputError> {
        Ok((
            self.isotherm.point(minute, t)?,
            self.zones.point(minute, t)?,
            self.shear.point(minute, t)?,
        ))
    }

    /// Compute complete curves from per-minute nodal temperatures [°C].
    pub fn check(&self, frames: &[impl AsRef<[f64]>]) -> Result<Check, InputError> {
        Ok(Check {
            isotherm500: self.isotherm.series(frames)?,
            zones: self.zones.series(frames)?,
            shear: self.shear.series(frames)?,
            bar_temperatures_c: frames
                .iter()
                .map(|frame| {
                    self.samples
                        .iter()
                        .map(|&(triangle, weights)| {
                            self.mesh.eval(frame.as_ref(), triangle, weights)
                        })
                        .collect()
                })
                .collect(),
        })
    }

    /// Compute only the requested minute [min] from its nodal temperatures [°C].
    pub fn trace(&self, minute: usize, t: &[f64]) -> Result<Trace, InputError> {
        use Bending::{Hogging, Sagging};
        Ok(Trace {
            minute,
            isotherm500: [
                self.isotherm.trace(minute, t, Sagging)?,
                self.isotherm.trace(minute, t, Hogging)?,
            ],
            zones: [
                self.zones.trace(minute, t, Sagging)?,
                self.zones.trace(minute, t, Hogging)?,
            ],
            shear: self.shear.trace(minute, t)?,
        })
    }
}
