//! Independent glass-transition warning for longitudinal GFRP rows.
//!
//! Each end supplies its own temperature fields on the section mesh. The
//! span field cannot stand in for either anchorage. This thermal screen
//! neither establishes bond resistance nor changes mechanical failure times.
//! See `docs/validation/frp/README.md`, PYRO-42.

use super::flexure::LocatedBar;
use crate::mesh::Mesh;
use crate::project::{Project, ProjectError};
use crate::reinforcement::{BarRow, ReinforcementMaterial};
use serde::Serialize;

pub use super::flexure::InputError;

/// Nodal temperatures at the two member ends for one minute. Use `None`
/// for an unobserved end, including when only the span has been analysed.
#[derive(Clone, Copy, Debug, Default)]
pub struct EndFields<'a> {
    /// Start anchorage, in mesh node order [°C].
    pub start: Option<&'a [f64]>,
    /// End anchorage, in mesh node order [°C].
    pub end: Option<&'a [f64]>,
}

/// Hottest bar centre in a row at one end and minute.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct HottestBar {
    /// Zero-based index within the row, first in project order on a tie.
    pub index: usize,
    /// Interpolated bar temperature [°C].
    pub temperature_c: f64,
}

/// Evidence for one end of a longitudinal GFRP row.
#[derive(Debug, PartialEq, Serialize)]
pub struct EndHistory {
    /// Hottest bar by minute from zero, with gaps preserved.
    pub hottest: Vec<Option<HottestBar>>,
    /// First minute with an unavailable field [min], if any.
    pub first_missing_min: Option<usize>,
    /// First minute with a temperature at or above the specified T_g [min].
    pub first_reached_min: Option<usize>,
}

/// Thermal warning for the complete history of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    /// At least one end reached T_g, even if other samples are missing.
    Reached {
        /// First observation at or above T_g at either end [min], without interpolation.
        first_minute: usize,
    },
    /// Both histories are complete and strictly below the specified T_g.
    BelowTg,
    /// Missing T_g or incomplete end data with no known reach.
    Unevaluated,
}

/// One longitudinal GFRP row and its independent temperature check.
#[derive(Debug, PartialEq, Serialize)]
pub struct RowCheck {
    /// Zero-based row within the original face, counting steel rows too.
    pub row: usize,
    /// Product glass transition temperature [°C], when known.
    pub t_g_c: Option<f64>,
    /// Start anchorage evidence.
    pub start: EndHistory,
    /// End anchorage evidence.
    pub end: EndHistory,
    /// Combined result over both ends.
    #[serde(flatten)]
    pub status: Status,
}

/// GFRP rows only, in file order within each face. Steel retains the
/// assumed anchorage of the steel checks. Stirrups are outside this screen.
#[derive(Debug, PartialEq, Serialize)]
pub struct AnchorageSeries {
    /// Longitudinal rows measured from the bottom face.
    pub bottom: Vec<RowCheck>,
    /// Longitudinal rows measured from the top face.
    pub top: Vec<RowCheck>,
}

/// Prepared bar-centre interpolation for both anchorage zones.
pub struct Anchorage<'mesh> {
    mesh: &'mesh Mesh,
    /// Expected last minute [min].
    duration_min: usize,
    bottom: Vec<PreparedRow>,
    top: Vec<PreparedRow>,
}

struct PreparedRow {
    row: usize,
    /// Product glass transition temperature [°C].
    t_g_c: Option<f64>,
    bars: Vec<LocatedBar>,
}

impl<'mesh> Anchorage<'mesh> {
    /// Validate the layout and locate the longitudinal GFRP bars once.
    /// No mechanical resistance or stirrup bend strength is required.
    pub fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        if project.duration_min == 0 {
            return Err(InputError::Project(ProjectError::InvalidDuration));
        }
        let mut bars = project
            .longitudinal_bars()
            .map_err(InputError::Project)?
            .enumerate();
        // Project::longitudinal_bars follows the bottom then top file order.
        let mut prepare = |rows: &[BarRow]| -> Result<Vec<PreparedRow>, InputError> {
            let mut prepared = Vec::new();
            for (row, spec) in rows.iter().enumerate() {
                let row_bars = bars.by_ref().take(spec.n as usize);
                let ReinforcementMaterial::Gfrp { t_g_c, .. } = spec.material else {
                    row_bars.for_each(drop);
                    continue;
                };
                prepared.push(PreparedRow {
                    row,
                    t_g_c,
                    bars: row_bars
                        .map(|(index, bar)| LocatedBar::new(mesh, index, bar))
                        .collect::<Result<_, _>>()?,
                });
            }
            Ok(prepared)
        };
        let (bottom, top) = match &project.reinforcement {
            Some(layout) => (prepare(&layout.bottom)?, prepare(&layout.top)?),
            None => (Vec::new(), Vec::new()),
        };
        Ok(Self {
            mesh,
            duration_min: project.duration_min as usize,
            bottom,
            top,
        })
    }

    /// Check every minute from zero through the project duration. Keep an
    /// entry for every minute, including gaps, so observations cannot shift.
    pub fn series(&self, frames: &[EndFields<'_>]) -> Result<AnchorageSeries, InputError> {
        if frames.len().checked_sub(1) != Some(self.duration_min) {
            return Err(InputError::FrameCount);
        }
        for (minute, fields) in frames.iter().enumerate() {
            for (end, field) in [("start", fields.start), ("end", fields.end)] {
                if let Some(t) = field
                    && (t.len() != self.mesh.nodes.len() || t.iter().any(|v| !v.is_finite()))
                {
                    return Err(InputError::InvalidAnchorageField { end, minute });
                }
            }
        }
        let check = |row: &PreparedRow| row.check(self.mesh, frames);
        Ok(AnchorageSeries {
            bottom: self.bottom.iter().map(check).collect(),
            top: self.top.iter().map(check).collect(),
        })
    }
}

impl PreparedRow {
    fn check(&self, mesh: &Mesh, frames: &[EndFields<'_>]) -> RowCheck {
        let start = self.history(mesh, frames.iter().map(|f| f.start));
        let end = self.history(mesh, frames.iter().map(|f| f.end));
        let earliest = [start.first_reached_min, end.first_reached_min]
            .into_iter()
            .flatten()
            .min();
        let status = if let Some(first_minute) = earliest {
            Status::Reached { first_minute }
        } else if self.t_g_c.is_none()
            || start.first_missing_min.is_some()
            || end.first_missing_min.is_some()
        {
            Status::Unevaluated
        } else {
            Status::BelowTg
        };
        RowCheck {
            row: self.row,
            t_g_c: self.t_g_c,
            start,
            end,
            status,
        }
    }

    fn history<'a>(
        &self,
        mesh: &Mesh,
        fields: impl Iterator<Item = Option<&'a [f64]>>,
    ) -> EndHistory {
        let hottest: Vec<_> = fields
            .map(|field| {
                let t = field?;
                self.bars
                    .iter()
                    .enumerate()
                    .map(|(index, bar)| HottestBar {
                        index,
                        temperature_c: bar.temperature(mesh, t),
                    })
                    .reduce(|a, b| {
                        if b.temperature_c > a.temperature_c {
                            b
                        } else {
                            a
                        }
                    })
            })
            .collect();
        let first_missing_min = hottest.iter().position(Option::is_none);
        let first_reached_min = self.t_g_c.and_then(|tg| {
            hottest
                .iter()
                .position(|sample| sample.is_some_and(|bar| bar.temperature_c >= tg))
        });
        EndHistory {
            hottest,
            first_missing_min,
            first_reached_min,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Shape;
    use crate::section::SLAB_STRIP;

    fn hybrid() -> Project {
        let mut p =
            Project::from_json(include_str!("../../../../docs/examples/hybrid-astm.json")).unwrap();
        p.duration_min = 3;
        p
    }

    fn both(t: &[f64]) -> EndFields<'_> {
        EndFields {
            start: Some(t),
            end: Some(t),
        }
    }

    #[test]
    fn first_observed_reach_survives_gaps_and_cooling_at_either_end() {
        let p = hybrid();
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Anchorage::new(&p, &mesh).unwrap();
        let cool = vec![20.0; mesh.nodes.len()];
        let equal = vec![110.0; mesh.nodes.len()];
        let hot = vec![180.0; mesh.nodes.len()];
        let frames = [
            both(&cool),
            EndFields {
                start: None,
                end: Some(&equal),
            },
            EndFields {
                start: Some(&hot),
                end: None,
            },
            both(&cool),
        ];
        let report = method.series(&frames).unwrap();
        assert_eq!(report.bottom.len(), 1);
        assert!(report.top.is_empty());
        let row = &report.bottom[0];
        assert_eq!(row.status, Status::Reached { first_minute: 1 });
        assert_eq!(row.start.first_missing_min, Some(1));
        assert_eq!(row.start.first_reached_min, Some(2));
        assert_eq!(row.end.first_missing_min, Some(2));
        assert_eq!(row.end.first_reached_min, Some(1));
        // A uniform field is exact after clamping to the nodal range.
        assert_eq!(
            row.end.hottest[1],
            Some(HottestBar {
                index: 0,
                temperature_c: 110.0
            })
        );
        assert_eq!(row.end.hottest[3].unwrap().temperature_c, 20.0);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["bottom"][0]["status"], "reached");
        assert_eq!(json["bottom"][0]["first_minute"], 1);
        assert!(json["bottom"][0]["start"]["hottest"][1].is_null());

        let mut only_start = [EndFields::default(); 4];
        only_start[0].start = Some(&equal);
        let row = &method.series(&only_start).unwrap().bottom[0];
        assert_eq!(row.status, Status::Reached { first_minute: 0 });
        assert!(row.end.hottest.iter().all(Option::is_none));
    }

    #[test]
    fn below_tg_requires_both_complete_histories_and_a_known_threshold() {
        let mut p = hybrid();
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Anchorage::new(&p, &mesh).unwrap();
        let cool = vec![110.0_f64.next_down(); mesh.nodes.len()];
        let mut frames = [both(&cool); 4];
        let status = |fields: &[EndFields<'_>]| method.series(fields).unwrap().bottom[0].status;
        assert_eq!(status(&frames), Status::BelowTg);
        frames[3].end = None;
        assert_eq!(status(&frames), Status::Unevaluated);
        assert_eq!(status(&[EndFields::default(); 4]), Status::Unevaluated);

        let r = p.reinforcement.as_mut().unwrap();
        let ReinforcementMaterial::Gfrp { ref mut t_g_c, .. } = r.bottom[0].material else {
            unreachable!()
        };
        *t_g_c = None;
        let hot = vec![500.0; mesh.nodes.len()];
        let report = Anchorage::new(&p, &mesh)
            .unwrap()
            .series(&[both(&hot); 4])
            .unwrap();
        let row = &report.bottom[0];
        assert_eq!(row.status, Status::Unevaluated);
        assert_eq!(row.t_g_c, None);
        assert_eq!(row.start.first_reached_min, None);
        assert_eq!(row.start.hottest[0].unwrap().temperature_c, 500.0);
    }

    #[test]
    fn imposed_fields_track_the_hottest_bar_and_original_row_indices() {
        let mut p = hybrid();
        let layout = p.reinforcement.as_mut().unwrap();
        let mut upper = layout.bottom[0];
        upper.n = 2;
        upper.a_mm = 100.0;
        let ReinforcementMaterial::Gfrp { ref mut t_g_c, .. } = upper.material else {
            unreachable!()
        };
        *t_g_c = Some(120.0);
        layout.top.push(upper); // Steel at index 0, then GFRP.
        layout.stirrups.as_mut().unwrap().f_fb_mpa = None;
        let mesh = Mesh::rectangle(0.3, 0.5, 14, 17);
        let method = Anchorage::new(&p, &mesh).unwrap();
        // Piecewise linear fields [°C], x and y in metres. The ridge lies
        // on a mesh line. The row maximum moves from the right to the middle.
        let slope: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, y]| 25.0 + 350.0 * x + 50.0 * y)
            .collect();
        let ridge: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, y]| 130.0 - 500.0 * (x - 0.15).abs() - 100.0 * y)
            .collect();
        let cool = vec![20.0; mesh.nodes.len()];
        let report = method
            .series(&[
                both(&cool),
                EndFields {
                    start: Some(&slope),
                    end: Some(&cool),
                },
                EndFields {
                    start: Some(&ridge),
                    end: Some(&cool),
                },
                both(&cool),
            ])
            .unwrap();
        assert_eq!(report.top.len(), 1);
        let (bottom, top) = (&report.bottom[0], &report.top[0]);
        assert_eq!((bottom.row, top.row), (0, 1));
        assert_eq!(bottom.status, Status::Reached { first_minute: 1 });
        assert_eq!(bottom.end.first_reached_min, None);
        assert_eq!(top.status, Status::BelowTg);
        // Peak absolute error 2.8422e-14 °C over the imposed beam and slab fields.
        for (row, minute, index, expected) in [
            (bottom, 1, 2, 118.0), // x = 0.26, y = 0.04
            (bottom, 2, 1, 126.0), // x = 0.15, y = 0.04
            (top, 1, 1, 115.0),    // x = 0.20, y = 0.40
        ] {
            let peak = row.start.hottest[minute].unwrap();
            assert_eq!(peak.index, index);
            let error = (peak.temperature_c - expected).abs();
            assert!(error < 3.6e-14, "absolute error {error:e} °C");
        }
    }

    #[test]
    fn slab_samples_the_thermal_strip_centre_and_keeps_the_first_tie() {
        let mut p = hybrid();
        p.section = Shape::Slab { h: 220.0 };
        let mesh = p.section().unwrap().mesh(0.01);
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, _]| 20.0 + 160.0 * x / SLAB_STRIP)
            .collect();
        let report = Anchorage::new(&p, &mesh)
            .unwrap()
            .series(&[both(&t); 4])
            .unwrap();
        let row = &report.bottom[0];
        assert_eq!(row.status, Status::BelowTg);
        let peak = row.start.hottest[0].unwrap();
        assert_eq!(peak.index, 0);
        // Zero measured error. Use the same bound as the imposed beam fields.
        assert!((peak.temperature_c - 100.0).abs() < 3.6e-14);
    }

    #[test]
    fn steel_rows_and_gfrp_stirrups_never_create_longitudinal_warnings() {
        let mut p = hybrid();
        p.reinforcement.as_mut().unwrap().bottom.clear();
        let mesh = p.section().unwrap().mesh(0.025);
        for layout in [p.reinforcement.clone(), None] {
            p.reinforcement = layout;
            let report = Anchorage::new(&p, &mesh)
                .unwrap()
                .series(&[EndFields::default(); 4])
                .unwrap();
            assert!(report.bottom.is_empty() && report.top.is_empty());
        }
    }

    #[test]
    fn malformed_fields_are_errors_even_after_an_observed_reach() {
        let p = hybrid();
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Anchorage::new(&p, &mesh).unwrap();
        let hot = vec![120.0; mesh.nodes.len()];
        assert_eq!(method.series(&[both(&hot); 3]), Err(InputError::FrameCount));
        let mut frames = [both(&hot); 4];
        frames[2].end = Some(&hot[1..]);
        assert_eq!(
            method.series(&frames),
            Err(InputError::InvalidAnchorageField {
                end: "end",
                minute: 2
            })
        );
        let mut invalid = hot.clone();
        invalid[0] = f64::NAN;
        frames[1].start = Some(&invalid);
        assert_eq!(
            method.series(&frames),
            Err(InputError::InvalidAnchorageField {
                end: "start",
                minute: 1
            })
        );
        let wrong_mesh = Mesh::rectangle(0.1, 0.5, 4, 20);
        assert!(matches!(
            Anchorage::new(&p, &wrong_mesh),
            Err(InputError::BarOutsideMesh { bar: 1 })
        ));
    }
}
