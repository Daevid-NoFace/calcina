//! Mechanical comparisons on one borrowed span temperature history.
//!
//! The caller supplies the mesh and frames of the base project. Only mechanical
//! inputs may vary. Each variant locates its own bars on the original mesh.

use super::{
    aci_flexure::AciFlexure,
    isotherm500::{DemandCheck, FailureTime, InputError, Isotherm500, ResistanceSeries},
    shear::{Shear, ShearSeries},
};
use crate::{
    mesh::Mesh,
    project::{Project, ProjectError},
    reinforcement::{Actions, BarRow, ReinforcementMaterial},
    standards::frp::FrpModel,
};
use serde::Serialize;
use std::fmt;

mod request;
pub use request::ComparisonRequest;

/// Mechanical methods used for a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Steel, EC2 Annex B.1 flexure and Annex D shear.
    Ec2,
    /// Longitudinal GFRP or hybrid, ACI flexure and shear on the reduced section.
    Aci,
}

/// Active check that first lost resistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Governing {
    /// Bending failed first.
    Flexure,
    /// Shear failed first.
    Shear,
    /// Both failed at the same time.
    Both,
}

/// Failure times [min]. Absent checks have zero or missing demand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FailureTimes {
    /// Signed bending action, using its own tension face.
    pub flexure: Option<FailureTime>,
    /// Shear action, including an indeterminate result if the bend strength is missing.
    pub shear: Option<FailureTime>,
    /// First failure across active actions, or their common verification status.
    pub first: Option<FailureTime>,
    /// Governing action only if a first failure is established.
    pub governing: Option<Governing>,
}

impl FailureTimes {
    fn new(flexure: Option<FailureTime>, shear: Option<FailureTime>) -> Self {
        use FailureTime::{FireNotCompleted, Indeterminate, Survived};
        let mut first: Option<FailureTime> = None;
        let mut governing = None;
        let mut gap = None;
        for (check, time) in [(Governing::Flexure, flexure), (Governing::Shear, shear)] {
            match time {
                Some(
                    FailureTime::Failed { minute }
                    | FailureTime::FailedHeating { minute }
                    | FailureTime::FailedCooling { minute },
                ) => match first.and_then(FailureTime::failed_minute) {
                    Some(earlier) if earlier < minute => {}
                    Some(earlier) if earlier == minute => {
                        governing = Some(Governing::Both);
                    }
                    _ => {
                        first = time;
                        governing = Some(check);
                    }
                },
                Some(Indeterminate { first_unknown_min }) => {
                    gap = Some(gap.map_or(first_unknown_min, |k: usize| k.min(first_unknown_min)));
                }
                Some(Survived { .. } | FireNotCompleted { .. }) if first.is_none() => first = time,
                _ => {}
            }
        }
        // A gap at k permits a crossing anywhere after minute k - 1.
        if let Some(k) = gap
            && first
                .and_then(FailureTime::failed_minute)
                .is_none_or(|minute| minute > k as f64 - 1.0)
        {
            first = Some(Indeterminate {
                first_unknown_min: k,
            });
            governing = None;
        }
        Self {
            flexure,
            shear,
            first,
            governing,
        }
    }
}

/// Complete resistance histories for one variant.
#[derive(Debug, Serialize)]
pub struct Variant {
    /// Method selected from the reinforcement.
    pub method: Method,
    /// Design actions [kN·m, kN], including any unavailable shear check.
    pub actions: Actions,
    /// Both signed moment curves [N·m].
    pub flexure: ResistanceSeries,
    /// Governing shear [N]. Absent only for GFRP links missing their bend strength.
    pub shear: Option<ShearSeries>,
    /// Reason for a missing shear curve, omitted for a complete variant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shear_error: Option<&'static str>,
    /// Failure times for the supplied actions [min].
    pub times: FailureTimes,
}

/// Shared preparation for single checks and comparisons with longitudinal GFRP.
pub(super) struct AciChecks<'mesh> {
    pub(super) flexure: AciFlexure<'mesh>,
    pub(super) shear: Option<Shear<'mesh>>,
    actions: Actions,
}

impl<'mesh> AciChecks<'mesh> {
    pub(super) fn new(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let flexure = AciFlexure::new(project, mesh)?;
        let shear = match Shear::aci(project, mesh) {
            Ok(check) => Some(check),
            Err(InputError::MissingBendStrength) => None,
            Err(error) => return Err(error),
        };
        Ok(Self {
            flexure,
            shear,
            actions: project.actions.unwrap_or_default(),
        })
    }

    pub(super) fn series(&self, frames: &[impl AsRef<[f64]>]) -> Result<Variant, InputError> {
        Ok(Variant::new(
            Method::Aci,
            self.actions,
            self.flexure.series(frames)?,
            self.shear.as_ref().map(|s| s.series(frames)).transpose()?,
        ))
    }
}

/// Signed differences B − A. An unresolved operand leaves the difference absent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Difference {
    /// Elapsed time [min].
    pub minute: usize,
    /// Sagging moment difference [N·m].
    pub sagging_nm: Option<f64>,
    /// Hogging moment difference [N·m], retaining the negative moment convention.
    pub hogging_nm: Option<f64>,
    /// Shear resistance difference [N].
    pub shear_n: Option<f64>,
}

/// Two variants evaluated on the same thermal history.
#[derive(Debug, Serialize)]
pub struct Pair {
    /// Reference variant.
    pub a: Variant,
    /// Alternative variant.
    pub b: Variant,
    /// B − A from minute zero through the end of the simulation.
    pub differences: Vec<Difference>,
    /// B − A [min] only for identical actions and two known first failures.
    pub failure_delta_min: Option<f64>,
}

/// Zero-based longitudinal row within one face, counting all materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Row measured from the bottom.
    Bottom(usize),
    /// Row measured from the top.
    Top(usize),
}

/// One mechanical input replaced independently at each point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    /// Row axis distance from its face and sides [mm].
    AxisDistanceMm(Row),
    /// Bar diameter at fixed axis distance [mm].
    DiameterMm(Row),
    /// Positive integer number of bars in the row [–].
    BarCount(Row),
    /// Concrete cylinder strength for the section [MPa].
    ConcreteStrengthMpa,
    /// Design tensile strength of one longitudinal GFRP row at 20 °C [MPa].
    GfrpStrengthMpa(Row),
}

/// A comparison request or an individual sweep value that cannot be evaluated.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Invalid project, frame or method input.
    Input(InputError),
    /// Geometry, exposure, gas curve or duration differs from the base project.
    ThermalMismatch,
    /// The requested row does not exist.
    MissingRow(Row),
    /// The requested row uses steel.
    SteelRow(Row),
    /// The requested count is outside the positive integer range.
    InvalidBarCount,
}

impl From<InputError> for Error {
    fn from(error: InputError) -> Self {
        Self::Input(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(error) => error.fmt(f),
            Self::ThermalMismatch => f.write_str("thermal inputs differ from the cached project"),
            Self::MissingRow(row) => write!(f, "missing longitudinal row {row:?}"),
            Self::SteelRow(row) => write!(f, "GFRP strength cannot be set on steel row {row:?}"),
            Self::InvalidBarCount => {
                f.write_str("bar count must be a positive integer in the u32 range")
            }
        }
    }
}

impl std::error::Error for Error {}

/// One sample in request order. Invalid points retain their value and cause.
#[derive(Debug, PartialEq)]
pub struct SweepPoint {
    /// Input in the units of the selected parameter.
    pub value: f64,
    /// Failure times [min] or the error for this point alone.
    pub result: Result<FailureTimes, Error>,
}

/// A borrowed mesh and temperature frames [°C] for one project.
pub struct Comparison<'a, F> {
    base: &'a Project,
    mesh: &'a Mesh,
    frames: &'a [F],
}

impl<'a, F: AsRef<[f64]>> Comparison<'a, F> {
    /// Bind the base project to its thermal result, including the initial frame.
    pub fn new(base: &'a Project, mesh: &'a Mesh, frames: &'a [F]) -> Result<Self, Error> {
        if base.duration_min == 0 {
            return Err(InputError::Project(ProjectError::InvalidDuration).into());
        }
        if frames.len().checked_sub(1) != Some(base.duration_min as usize) {
            return Err(InputError::FrameCount.into());
        }
        for (minute, frame) in frames.iter().enumerate() {
            let t = frame.as_ref();
            if t.len() != mesh.nodes.len() || t.iter().any(|v| !v.is_finite()) {
                return Err(InputError::InvalidFrame { minute }.into());
            }
        }
        base.section().map_err(InputError::Project)?;
        Ok(Self { base, mesh, frames })
    }

    /// Compare the base project A with B. Normalize default face exposures first.
    pub fn variants(&self, b: &Project) -> Result<Pair, Error> {
        same_thermal_inputs(self.base, b)?;
        self.pair(self.base, b)
    }

    /// Compare A = Bisby with B = Saafi for every GFRP row and stirrup.
    pub fn models(&self) -> Result<Pair, Error> {
        if !self
            .base
            .reinforcement
            .as_ref()
            .is_some_and(|r| r.has_gfrp())
        {
            return Err(InputError::MissingLongitudinalGfrp.into());
        }
        let [a, b] = [FrpModel::Bisby, FrpModel::Saafi].map(|selected| {
            let mut project = self.base.clone();
            if let Some(layout) = &mut project.reinforcement {
                let rows = layout.bottom.iter_mut().chain(&mut layout.top);
                let links = layout.stirrups.iter_mut().map(|s| &mut s.material);
                for material in rows.map(|r| &mut r.material).chain(links) {
                    if let ReinforcementMaterial::Gfrp { model, .. } = material {
                        *model = selected;
                    }
                }
            }
            project
        });
        self.pair(&a, &b)
    }

    /// Evaluate only the requested values, preserving duplicates and point errors.
    /// Drop the intermediate resistance curves after each point.
    pub fn sweep(&self, parameter: Parameter, values: &[f64]) -> Vec<SweepPoint> {
        values
            .iter()
            .map(|&value| {
                let mut project = self.base.clone();
                let result = parameter
                    .set(&mut project, value)
                    .and_then(|()| self.run(&project).map(|v| v.times));
                SweepPoint { value, result }
            })
            .collect()
    }

    fn run(&self, project: &Project) -> Result<Variant, Error> {
        if project.reinforcement.as_ref().is_some_and(|r| r.has_gfrp()) {
            return Ok(AciChecks::new(project, self.mesh)?.series(self.frames)?);
        }
        Ok(Variant::new(
            Method::Ec2,
            project.actions.unwrap_or_default(),
            Isotherm500::new(project, self.mesh)?.series(self.frames)?,
            Some(Shear::new(project, self.mesh)?.series(self.frames)?),
        ))
    }

    fn pair(&self, a: &Project, b: &Project) -> Result<Pair, Error> {
        let a = self.run(a)?;
        let b = self.run(b)?;
        let differences = a
            .flexure
            .points
            .iter()
            .zip(&b.flexure.points)
            .map(|(left, right)| {
                let minute = left.minute;
                let delta = |x: Option<f64>, y: Option<f64>| x.zip(y).map(|(x, y)| y - x);
                let shear = |variant: &Variant| variant.shear.as_ref()?.points[minute].resistance_n;
                Difference {
                    minute,
                    sagging_nm: delta(left.sagging.moment(), right.sagging.moment()),
                    hogging_nm: delta(left.hogging.moment(), right.hogging.moment()),
                    shear_n: delta(shear(&a), shear(&b)),
                }
            })
            .collect();
        let failure_delta_min = match (
            a.times.first.and_then(FailureTime::failed_minute),
            b.times.first.and_then(FailureTime::failed_minute),
        ) {
            (Some(x), Some(y)) if a.actions == b.actions => Some(y - x),
            _ => None,
        };
        Ok(Pair {
            a,
            b,
            differences,
            failure_delta_min,
        })
    }
}

fn same_thermal_inputs(a: &Project, b: &Project) -> Result<(), Error> {
    if b.duration_min != a.duration_min
        || b.fire != a.fire
        || b.section != a.section
        || b.section().map_err(InputError::Project)? != a.section().map_err(InputError::Project)?
    {
        return Err(Error::ThermalMismatch);
    }
    Ok(())
}

impl Variant {
    fn new(
        method: Method,
        actions: Actions,
        flexure: ResistanceSeries,
        shear: Option<ShearSeries>,
    ) -> Self {
        let flexure_time = match flexure.demand {
            DemandCheck::Checked { failure, .. } => Some(failure),
            DemandCheck::SlabLateralExposure => Some(unknown_from_start()),
            DemandCheck::ZeroDemand | DemandCheck::NoDemand => None,
        };
        let shear_time = match &shear {
            Some(series) => series.failure,
            None => actions
                .v_ed_fi_kn
                .filter(|v| *v > 0.0)
                .map(|_| unknown_from_start()),
        };
        let times = FailureTimes::new(flexure_time, shear_time);
        Self {
            method,
            actions,
            flexure,
            shear_error: shear.is_none().then_some("missing_bend_strength"),
            shear,
            times,
        }
    }
}

fn unknown_from_start() -> FailureTime {
    FailureTime::Indeterminate {
        first_unknown_min: 0,
    }
}

impl Row {
    fn get_mut(self, project: &mut Project) -> Result<&mut BarRow, Error> {
        project
            .reinforcement
            .as_mut()
            .and_then(|r| match self {
                Self::Bottom(i) => r.bottom.get_mut(i),
                Self::Top(i) => r.top.get_mut(i),
            })
            .ok_or(Error::MissingRow(self))
    }
}

impl Parameter {
    fn set(self, project: &mut Project, value: f64) -> Result<(), Error> {
        match self {
            Self::ConcreteStrengthMpa => project.materials.get_or_insert_default().f_ck_mpa = value,
            Self::AxisDistanceMm(target) => target.get_mut(project)?.a_mm = value,
            Self::DiameterMm(target) => target.get_mut(project)?.diameter_mm = value,
            Self::BarCount(target) => {
                if value.fract() != 0.0 || !(1.0..=f64::from(u32::MAX)).contains(&value) {
                    return Err(Error::InvalidBarCount);
                }
                target.get_mut(project)?.n = value as u32;
            }
            Self::GfrpStrengthMpa(target) => match &mut target.get_mut(project)?.material {
                ReinforcementMaterial::Gfrp { f_fu_mpa, .. } => *f_fu_mpa = value,
                ReinforcementMaterial::Steel {} => return Err(Error::SteelRow(target)),
            },
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        project::{Fire, Shape},
        section::Exposure,
    };
    use FailureTime::{Failed, Indeterminate, Survived};

    fn beam() -> (Project, Mesh, Vec<Vec<f64>>) {
        let mut p =
            Project::from_json(include_str!("../../../../docs/examples/hybrid-astm.json")).unwrap();
        p.duration_min = 2;
        p.actions = Some(Actions {
            m_ed_fi_knm: Some(-30.0),
            v_ed_fi_kn: Some(5.0),
        });
        let mesh = p.section().unwrap().mesh(0.025);
        let frames = [20.0, 250.0, 600.0].map(|t| vec![t; mesh.nodes.len()]);
        (p, mesh, frames.into())
    }

    #[test]
    fn compares_steel_and_hybrid_with_signed_differences_in_both_directions() {
        let (hybrid, mesh, frames) = beam();
        let mut steel = hybrid.clone();
        let layout = steel.reinforcement.as_mut().unwrap();
        layout.bottom[0].material = ReinforcementMaterial::Steel {};
        layout.top[0].diameter_mm = 16.0;
        let links = layout.stirrups.as_mut().unwrap();
        links.material = ReinforcementMaterial::Steel {};
        links.f_fb_mpa = None;
        // The worker can supply borrowed slices from one flat temperature buffer.
        let flat = frames.concat();
        let slices: Vec<_> = flat.chunks_exact(mesh.nodes.len()).collect();
        let study = Comparison::new(&steel, &mesh, &slices).unwrap();
        let pair = study.variants(&hybrid).unwrap();
        assert_eq!((pair.a.method, pair.b.method), (Method::Ec2, Method::Aci));
        let flexure = Isotherm500::new(&steel, &mesh)
            .unwrap()
            .series(&frames)
            .unwrap();
        let shear = Shear::new(&steel, &mesh).unwrap().series(&frames).unwrap();
        assert_eq!(pair.a.flexure, flexure);
        assert_eq!(pair.a.times.shear, shear.failure);
        assert_eq!(pair.differences.len(), frames.len());
        for (i, diff) in pair.differences.iter().enumerate() {
            let a = flexure.points[i];
            let b = pair.b.flexure.points[i];
            let v = pair.b.shear.as_ref().unwrap().points[i]
                .resistance_n
                .unwrap();
            assert_eq!(diff.minute, i);
            assert_eq!(
                diff.sagging_nm,
                Some(b.sagging.moment().unwrap() - a.sagging.moment().unwrap())
            );
            assert_eq!(
                diff.hogging_nm,
                Some(b.hogging.moment().unwrap() - a.hogging.moment().unwrap())
            );
            assert_eq!(
                diff.shear_n,
                Some(v - shear.points[i].resistance_n.unwrap())
            );
        }
        assert!(pair.differences[0].hogging_nm.unwrap() > 0.0);
        assert!(pair.failure_delta_min.is_some());
        assert!(matches!(
            study.models(),
            Err(Error::Input(InputError::MissingLongitudinalGfrp))
        ));
        let mut changed = hybrid;
        changed.actions.as_mut().unwrap().m_ed_fi_knm = Some(30.0);
        let other = study.variants(&changed).unwrap();
        assert!(matches!(other.b.times.first, Some(Failed { .. })));
        assert!(other.failure_delta_min.is_none());
    }

    #[test]
    fn rejects_changed_thermal_inputs_and_invalid_histories() {
        let (p, mesh, mut frames) = beam();
        let study = Comparison::new(&p, &mesh, &frames).unwrap();
        use Exposure::{Ambient, Fire as Hot};
        let mut b = p.clone();
        b.exposure = Some(vec![Hot, Hot, Ambient, Hot]);
        let pair = study.variants(&b).unwrap();
        assert!(pair.differences.iter().all(|d| d.sagging_nm == Some(0.0)));
        for changed in [
            Project {
                fire: Fire::Iso834,
                ..p.clone()
            },
            Project {
                duration_min: 1,
                ..p.clone()
            },
            Project {
                exposure: Some(vec![Hot; 4]),
                ..p.clone()
            },
            Project {
                section: Shape::Rect { b: 310.0, h: 500.0 },
                ..p.clone()
            },
        ] {
            assert!(matches!(
                study.variants(&changed),
                Err(Error::ThermalMismatch)
            ));
        }
        assert!(matches!(
            Comparison::new(&p, &mesh, &frames[..2]),
            Err(Error::Input(InputError::FrameCount))
        ));
        frames[1][0] = f64::NAN;
        assert!(matches!(
            Comparison::new(&p, &mesh, &frames),
            Err(Error::Input(InputError::InvalidFrame { minute: 1 }))
        ));
        frames[0].pop();
        assert!(matches!(
            Comparison::new(&p, &mesh, &frames),
            Err(Error::Input(InputError::InvalidFrame { minute: 0 }))
        ));
    }

    #[test]
    fn points_keep_order_and_validation_errors_without_rounding_counts() {
        let (p, mesh, frames) = beam();
        let study = Comparison::new(&p, &mesh, &frames).unwrap();
        let top = Row::Top(0);
        let values = [3.0, 1.5, 0.0, 1e12, 12.0, 2.0, 3.0];
        let points = study.sweep(Parameter::BarCount(top), &values);
        assert!(points.iter().map(|p| p.value).eq(values));
        assert_eq!(points[0], points[6]);
        for invalid in &points[1..4] {
            assert_eq!(invalid.result, Err(Error::InvalidBarCount));
        }
        let Err(Error::Input(InputError::Project(ProjectError::Mechanical(error)))) =
            &points[4].result
        else {
            panic!("expected invalid spacing for 12 bars");
        };
        assert_eq!(
            error.kind,
            crate::reinforcement::InputErrorKind::ClearSpacing
        );
        let original = study.variants(&p).unwrap().a.times;
        assert_eq!(points[5].result, Ok(original));
        assert_ne!(points[0].result.as_ref().unwrap().flexure, original.flexure);
        assert_eq!(
            study.sweep(Parameter::GfrpStrengthMpa(top), &[900.0])[0].result,
            Err(Error::SteelRow(top))
        );
        let missing = Row::Bottom(3);
        assert_eq!(
            study.sweep(Parameter::DiameterMm(missing), &[16.0])[0].result,
            Err(Error::MissingRow(missing))
        );
        assert_eq!(
            study.sweep(Parameter::ConcreteStrengthMpa, &[20.0])[0].result,
            Err(Error::Input(InputError::AciConcreteStrength))
        );
    }

    #[test]
    fn unsupported_slab_exposure_leaves_gaps_instead_of_zero_differences() {
        let (mut p, _, _) = beam();
        p.section = Shape::Slab { h: 200.0 };
        p.exposure = Some(vec![Exposure::Fire; 4]);
        p.reinforcement.as_mut().unwrap().stirrups = None;
        let mesh = p.section().unwrap().mesh(0.020);
        let frames = vec![vec![20.0; mesh.nodes.len()]; 3];
        let pair = Comparison::new(&p, &mesh, &frames)
            .unwrap()
            .models()
            .unwrap();
        assert_eq!(pair.a.times.first, Some(unknown_from_start()));
        assert!(pair.failure_delta_min.is_none());
        for diff in pair.differences {
            assert!(
                diff.sagging_nm.is_none() && diff.hogging_nm.is_none() && diff.shear_n.is_none()
            );
        }
    }

    #[test]
    fn missing_bend_strength_preserves_flexure_and_blocks_only_active_shear() {
        let (mut p, mesh, frames) = beam();
        p.reinforcement
            .as_mut()
            .unwrap()
            .stirrups
            .as_mut()
            .unwrap()
            .f_fb_mpa = None;
        let pair = Comparison::new(&p, &mesh, &frames)
            .unwrap()
            .models()
            .unwrap();
        assert!(pair.differences.iter().all(|d| d.shear_n.is_none()));
        assert!(pair.a.shear.is_none());
        assert!(matches!(pair.a.times.flexure, Some(Failed { .. })));
        assert_eq!(pair.a.times.shear, Some(unknown_from_start()));
        assert_eq!(pair.a.times.first, Some(unknown_from_start()));
        assert!(pair.a.times.governing.is_none());
        assert!(pair.failure_delta_min.is_none());
        p.actions.as_mut().unwrap().v_ed_fi_kn = Some(0.0);
        let study = Comparison::new(&p, &mesh, &frames).unwrap();
        let point = study
            .sweep(Parameter::ConcreteStrengthMpa, &[30.0])
            .pop()
            .unwrap();
        let times = point.result.unwrap();
        assert_eq!(times.first, times.flexure);
        assert_eq!(times.governing, Some(Governing::Flexure));
        p.actions = None;
        let unloaded = Comparison::new(&p, &mesh, &frames)
            .unwrap()
            .models()
            .unwrap();
        assert_eq!(unloaded.a.times, FailureTimes::new(None, None));
        assert!(unloaded.differences[1].sagging_nm.is_some());
    }

    #[test]
    fn parametric_comparison_keeps_phase_and_incomplete_cycles() {
        use FailureTime::{FailedCooling, FailedHeating, FireNotCompleted};
        let incomplete = Some(FireNotCompleted { through_min: 60 });
        let early = Some(FailedHeating { minute: 10.5 });
        let late = Some(FailedCooling { minute: 30.5 });
        assert_eq!(FailureTimes::new(incomplete, incomplete).first, incomplete);
        assert_eq!(FailureTimes::new(incomplete, late).first, late);
        assert_eq!(FailureTimes::new(late, early).first, early);
        assert_eq!(
            FailureTimes::new(late, late).governing,
            Some(Governing::Both)
        );
    }

    #[test]
    fn first_failure_handles_ties_survival_and_the_interval_before_a_gap() {
        let failed = Some(Failed { minute: 1.25 });
        let survived = Some(Survived { through_min: 2 });
        let gap = Some(Indeterminate {
            first_unknown_min: 2,
        });
        assert_eq!(
            FailureTimes::new(failed, failed).governing,
            Some(Governing::Both)
        );
        assert_eq!(FailureTimes::new(survived, survived).first, survived);
        assert_eq!(
            FailureTimes::new(None, failed).governing,
            Some(Governing::Shear)
        );
        assert_eq!(FailureTimes::new(survived, gap).first, gap);
        assert_eq!(FailureTimes::new(gap, failed).first, gap);
        assert_eq!(FailureTimes::new(failed, gap).first, gap);
        assert_eq!(
            FailureTimes::new(gap, Some(unknown_from_start())).first,
            Some(unknown_from_start())
        );
        let verified = Some(Failed { minute: 1.0 });
        assert_eq!(FailureTimes::new(verified, gap).first, verified);
        assert_eq!(
            FailureTimes::new(verified, failed).governing,
            Some(Governing::Flexure)
        );
        assert_eq!(
            FailureTimes::new(failed, verified).governing,
            Some(Governing::Shear)
        );
    }
}
