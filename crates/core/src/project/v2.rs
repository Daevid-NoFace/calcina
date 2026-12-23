//! Strict v2 reader. Only this schema can supply steel for an absent material.

use super::{Actions, Exposure, Fire, Materials, Project, Reinforcement, Report, Shape};
use crate::reinforcement::{BarRow, ReinforcementMaterial, Stirrups, default_theta_deg};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    section: Shape,
    exposure: Option<Vec<Exposure>>,
    fire: Fire,
    /// Fire duration [min].
    duration_min: u32,
    reinforcement: Option<Layout>,
    materials: Option<Materials>,
    actions: Option<Actions>,
    report: Option<Report>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Layout {
    bottom: Vec<Row>,
    top: Vec<Row>,
    stirrups: Option<Links>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    n: u32,
    /// Bar diameter [mm].
    diameter_mm: f64,
    /// Axis distance [mm].
    a_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Links {
    /// Stirrup diameter [mm].
    diameter_mm: f64,
    /// Longitudinal spacing [mm].
    spacing_mm: f64,
    legs: u32,
    /// Clear concrete cover [mm].
    cover_mm: f64,
    /// Compression strut angle [°].
    #[serde(default = "default_theta_deg")]
    theta_deg: f64,
}

fn steel(row: Row) -> BarRow {
    BarRow {
        material: ReinforcementMaterial::Steel {},
        n: row.n,
        diameter_mm: row.diameter_mm,
        a_mm: row.a_mm,
    }
}

pub(super) fn read(s: &str) -> serde_json::Result<Project> {
    let file: File = serde_json::from_str(s)?;
    Ok(Project {
        version: file.version,
        section: file.section,
        exposure: file.exposure,
        fire: file.fire,
        duration_min: file.duration_min,
        reinforcement: file.reinforcement.map(|r| Reinforcement {
            bottom: r.bottom.into_iter().map(steel).collect(),
            top: r.top.into_iter().map(steel).collect(),
            stirrups: r.stirrups.map(|s| Stirrups {
                material: ReinforcementMaterial::Steel {},
                f_fb_mpa: None,
                diameter_mm: s.diameter_mm,
                spacing_mm: s.spacing_mm,
                legs: s.legs,
                cover_mm: s.cover_mm,
                theta_deg: s.theta_deg,
            }),
        }),
        materials: file.materials,
        actions: file.actions,
        report: file.report,
    })
}
