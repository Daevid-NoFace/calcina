//! Mechanics of a solved section under a cooling fire.

use calcina_core::mechanics::isotherm500::Isotherm500;
use calcina_core::mechanics::{Bending, ThermalHistory};
use calcina_core::project::Project;
use calcina_core::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use calcina_core::standards::ec2_2004::SteelType;
use calcina_core::thermal2d::solve;

fn minute_frames(project: &Project, mesh: &calcina_core::mesh::Mesh) -> Vec<Vec<f64>> {
    let section = project.section().unwrap();
    let minutes = project.duration_min as usize;
    let per_minute = (60.0 / DT) as usize;
    let mut frames = vec![vec![T_INITIAL; mesh.nodes.len()]];
    solve(
        mesh,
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

    frames
}

#[test]
fn sx042a_beam_keeps_concrete_loss_and_only_hot_rolled_steel_recovers() {
    let mut project = Project::from_json(
        r#"{
        "version":4,"section":{"rect":{"b":300,"h":500}},"duration_min":180,
        "fire":{"parametric":{"o":0.1024,"b":1234,"q_td":181.8,"growth":"medium"}},
        "reinforcement":{"bottom":[{"n":3,"diameter_mm":16,"a_mm":40,"material":{"type":"steel"}}]}
    }"#,
    )
    .unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.0125);
    let minutes = project.duration_min as usize;
    let frames = minute_frames(&project, &mesh);
    let method = Isotherm500::new(&project, &mesh).unwrap();
    let mut history = ThermalHistory::new(project.fire);
    let mut area = f64::INFINITY;
    for (minute, frame) in frames.iter().enumerate() {
        let trace = method
            .trace(minute, history.advance(frame), Bending::Sagging)
            .unwrap();
        let retained = trace
            .steps
            .iter()
            .find(|s| s.quantity == "retained_concrete_area")
            .unwrap()
            .value;
        assert!(retained <= area, "minute {minute}");
        area = retained;
    }
    // The full section is 0.15 m².
    assert!(area < 0.135, "{area}");

    let [hot_rolled, cold_worked] = [SteelType::HotRolled, SteelType::ColdWorked].map(|steel| {
        project.materials.get_or_insert_default().steel = steel;
        Isotherm500::new(&project, &mesh)
            .unwrap()
            .series(&frames)
            .unwrap()
            .points
            .iter()
            .map(|p| p.sagging.moment().unwrap())
            .collect::<Vec<_>>()
    });
    // At 25 mm the 0.9 factor of EN 1992-1-1 §3.1.7(3) switching off raises the
    // resistance by 0.36 % at minute 7; this mesh has no such step.
    for minute in 0..=minutes {
        if minute > 0 {
            assert!(
                cold_worked[minute] <= cold_worked[minute - 1],
                "minute {minute}: {} > {}",
                cold_worked[minute],
                cold_worked[minute - 1]
            );
        }
        assert!(cold_worked[minute] <= hot_rolled[minute], "minute {minute}");
    }
    let lowest = hot_rolled.iter().copied().fold(f64::INFINITY, f64::min);
    eprintln!(
        "hot-rolled min {lowest}, end {}; cold-worked end {}",
        hot_rolled[minutes], cold_worked[minutes]
    );
    assert!(hot_rolled[minutes] > lowest);
}

#[test]
fn full_fire_verdicts() {
    use calcina_core::mechanics::isotherm500::{DemandCheck, FailureTime::*};
    use calcina_core::mechanics::shear::Shear;
    let project = Project::from_json(
        r#"{
        "version":4,"section":{"rect":{"b":100,"h":120}},"duration_min":240,
        "fire":{"parametric":{"o":0.15,"b":1500,"q_td":100,"growth":"medium"}},
        "reinforcement":{"bottom":[{"n":2,"diameter_mm":12,"a_mm":25,"material":{"type":"steel"}}]},
        "actions":{"m_ed_fi_knm":1,"v_ed_fi_kn":1}
    }"#,
    )
    .unwrap();
    let section = project.section().unwrap();
    let mesh = section.mesh(0.01);
    let frames = minute_frames(&project, &mesh);

    // Peak at 20 min. Capacity falls from 8.61 to 7.85 kN·m by the peak,
    // drops below 7.6 during cooling, then recovers to 8.61.
    let check = |duration, demand| {
        let mut p = project.clone();
        p.duration_min = duration;
        p.actions.as_mut().unwrap().m_ed_fi_knm = Some(demand);
        let series = Isotherm500::new(&p, &mesh)
            .unwrap()
            .series(&frames[..=duration as usize])
            .unwrap();
        assert!(!series.parametric_limits.unwrap().numerical_only);
        assert!(series.width_class_limit_min.is_none());
        let DemandCheck::Checked {
            failure,
            class_r_min: None,
            numerical_threshold_min: None,
            ..
        } = series.demand
        else {
            panic!("{:?}", series.demand)
        };
        let json = serde_json::to_value(series.demand).unwrap();
        assert!(json.get("numerical_threshold_min").is_none());
        failure
    };
    assert!(matches!(check(240, 8.0), FailedHeating { minute } if minute > 10. && minute < 20.));
    assert!(matches!(check(240, 7.6), FailedCooling { minute } if minute > 21. && minute < 30.));
    // Hottest node at 180 and 240 min respectively: 31.01 and 23.40 °C.
    for (duration, expected) in [
        (180, FireNotCompleted { through_min: 180 }),
        (240, Survived { through_min: 240 }),
    ] {
        assert_eq!(check(duration, 1.), expected);
        let mut p = project.clone();
        p.duration_min = duration;
        let shear = Shear::new(&p, &mesh)
            .unwrap()
            .series(&frames[..=duration as usize])
            .unwrap();
        assert_eq!(shear.failure, Some(expected));
        assert!(!shear.parametric_limits.unwrap().numerical_only);
    }
}
