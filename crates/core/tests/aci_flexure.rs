//! ASTM E119 span history for hybrid flexure and shear, with separate anchorage fields.

use calcina_core::mechanics::Bending;
use calcina_core::mechanics::aci_flexure::{AciFlexure, DemandCheck, FailureTime};
use calcina_core::mechanics::anchorage::{Anchorage, EndFields, Status};
use calcina_core::mechanics::shear::Shear;
use calcina_core::mesh::Mesh;
use calcina_core::project::Project;
use calcina_core::reinforcement::{Actions, ReinforcementMaterial};
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::standards::frp::FrpModel;
use calcina_core::thermal2d::solve;

fn hybrid_span() -> (Project, Mesh, Vec<Vec<f64>>) {
    let mut project =
        Project::from_json(include_str!("../../../docs/examples/hybrid-astm.json")).unwrap();
    project.actions = Some(Actions {
        m_ed_fi_knm: Some(150.0),
        v_ed_fi_kn: Some(75.0),
    });
    let section = project.section().unwrap();
    let mesh = section.mesh(0.012);
    let minutes = project.duration_min as usize;
    let per_minute = (60.0 / DT) as usize;
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(project.fire.gas()),
        DT,
        minutes * per_minute,
        |step, field| {
            if step.is_multiple_of(per_minute) {
                frames.push(field.to_vec());
            }
        },
    )
    .unwrap();
    (project, mesh, frames)
}

#[test]
fn hot_span_does_not_supply_anchorage_fields_or_turn_tg_into_a_failure_time() {
    let (mut project, mesh, span) = hybrid_span();
    let last = span.last().unwrap();
    let [x, y] = project
        .longitudinal_bars()
        .unwrap()
        .next()
        .unwrap()
        .thermal_xy;
    assert!(mesh.interpolate(last, x, y).unwrap() > 110.0);
    let method = Anchorage::new(&project, &mesh).unwrap();
    let mut fields = vec![EndFields::default(); span.len()];
    let status = |input: &[EndFields<'_>]| method.series(input).unwrap().bottom[0].status;
    assert_eq!(status(&fields), Status::Unevaluated);
    let cold = vec![T_INITIAL; mesh.nodes.len()];
    fields.fill(EndFields {
        start: Some(&cold),
        end: Some(&cold),
    });
    assert_eq!(status(&fields), Status::BelowTg);
    let hot = vec![120.0; mesh.nodes.len()];
    fields[5].end = Some(&hot);
    assert_eq!(status(&fields), Status::Reached { first_minute: 5 });

    let failures = |p: &Project| {
        let flexure = AciFlexure::new(p, &mesh).unwrap().series(&span).unwrap();
        let shear = Shear::aci(p, &mesh).unwrap().series(&span).unwrap();
        (flexure.demand, shear.failure)
    };
    let with_tg = failures(&project);
    let ReinforcementMaterial::Gfrp { ref mut t_g_c, .. } =
        project.reinforcement.as_mut().unwrap().bottom[0].material
    else {
        unreachable!()
    };
    *t_g_c = None;
    assert_eq!(failures(&project), with_tg);
}

#[test]
fn hybrid_astm_minute_curves_and_traces_use_the_selected_material_model() {
    let (mut project, mesh, frames) = hybrid_span();
    let minutes = project.duration_min as usize;
    let shear = Shear::aci(&project, &mesh).unwrap();
    let series = shear.series(&frames).unwrap();
    let Some(FailureTime::Failed { minute }) = series.failure else {
        panic!("expected shear failure, got {:?}", series.failure);
    };
    let crossing = minute.ceil() as usize;
    assert!(crossing > 0 && crossing <= minutes);
    let capacity = |i: usize| series.points[i].resistance_n.unwrap();
    let (before, after) = (capacity(crossing - 1), capacity(crossing));
    assert!(before >= 75e3 && after < 75e3);
    let interpolated = before + (after - before) * (minute - (crossing - 1) as f64);
    assert!((interpolated - 75e3).abs() < 1e-7);
    for i in [0, crossing, minutes] {
        let trace = shear.trace(i, &frames[i]).unwrap();
        assert_eq!(trace.point.resistance_n, series.points[i].resistance_n);
        assert_eq!(
            trace.point.leg_temperatures.sagging,
            series.points[i].leg_temperatures.sagging
        );
        assert!(
            trace.directions[0]
                .steps
                .iter()
                .all(|s| s.value.is_finite() && s.inputs.iter().all(|p| p.value.is_finite()))
        );
    }
    eprintln!(
        "Shear: t_fail = {minute:.6} min, V_60 = {:.6} kN",
        capacity(minutes) / 1000.0
    );

    let [saafi, bisby] =
        [FrpModel::Saafi, FrpModel::Bisby].map(|selected| {
            let row = &mut project.reinforcement.as_mut().unwrap().bottom[0];
            let ReinforcementMaterial::Gfrp { ref mut model, .. } = row.material else {
                panic!("expected GFRP")
            };
            *model = selected;
            let method = AciFlexure::new(&project, &mesh).unwrap();
            let series = method.series(&frames).unwrap();
            let DemandCheck::Checked {
                failure: FailureTime::Failed { minute },
                class_r_min: None,
                ..
            } = series.demand
            else {
                panic!("{selected:?}: {:?}", series.demand);
            };
            let crossing = minute.ceil() as usize;
            assert!(crossing > 0 && crossing <= minutes);
            let capacity = |i: usize| series.points[i].sagging.moment().unwrap();
            let (before, after) = (capacity(crossing - 1), capacity(crossing));
            assert!(before >= 150e3 && after < 150e3);
            let interpolated = before + (after - before) * (minute - (crossing - 1) as f64);
            assert!((interpolated - 150e3).abs() < 1e-7);
            for i in [0, crossing, minutes] {
                let point = method.point(i, &frames[i]).unwrap();
                assert_eq!(series.points[i], point);
                for (bending, resistance) in [
                    (Bending::Sagging, point.sagging),
                    (Bending::Hogging, point.hogging),
                ] {
                    let trace = method.trace(i, &frames[i], bending).unwrap();
                    assert_eq!(trace.resistance, resistance);
                    assert!(trace.limit_state.is_some());
                    assert!(trace.steps.iter().all(
                        |s| s.value.is_finite() && s.inputs.iter().all(|p| p.value.is_finite())
                    ));
                }
            }
            eprintln!(
                "{selected:?}: t_fail = {minute:.6} min, M_60 = {:.6} kN·m",
                capacity(minutes) / 1000.0
            );
            (capacity(0), capacity(minutes), minute)
        });
    assert!((saafi.0 - bisby.0).abs() < 1e-8);
    assert!((saafi.1 - bisby.1).abs() > 1.0 && (saafi.2 - bisby.2).abs() > 0.01);
}
