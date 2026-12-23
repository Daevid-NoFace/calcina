//! SCBEAM 662eca5, CLAUDE.md issues 1–7. Historical outputs come from
//! the original Java methods. Independent references and units are in
//! docs/validation/frp/README.md. No legacy solver is linked into Calcina.

use calcina_core::mechanics::aci_flexure::{AciFlexure, BendingTrace, TraceStep};
use calcina_core::mechanics::isotherm500::Isotherm500;
use calcina_core::mechanics::shear::Shear;
use calcina_core::mechanics::{
    BarLaw, Bending, CompressionBlock, EquilibriumError, LimitState, ReducedSection,
    solve_with_laws,
};
use calcina_core::mesh::Mesh;
use calcina_core::project::Project;
use calcina_core::reinforcement::{BarRow, ReinforcementMaterial};
use calcina_core::standards::ec2_2004::{Aggregate, SteelStrengthCurve, SteelType, k_c, k_es, k_s};
use calcina_core::standards::frp::FrpModel;
use std::cell::Cell;
use std::f64::consts::PI;

/// Cold cylinder strength and longitudinal modulus [MPa]. Each bottom row
/// specifies bar count, diameter [mm] and axis distance [mm].
fn beam(fc: f64, modulus: f64, rows: &[(u32, f64, f64)]) -> Project {
    let mut p = Project::from_json(
        r#"{
        "version":3,"section":{"rect":{"b":300,"h":500}},"fire":"iso834","duration_min":2,
        "actions":{"m_ed_fi_knm":50},
        "materials":{"max_aggregate_mm":15},
        "reinforcement":{"stirrups":{
            "diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":22,"f_fb_mpa":400,
            "material":{"type":"gfrp","f_fu_mpa":800,"e_f_mpa":50000,"model":"saafi"}
        }}
    }"#,
    )
    .unwrap();
    p.materials.as_mut().unwrap().f_ck_mpa = fc;
    let layout = p.reinforcement.as_mut().unwrap();
    layout.stirrups.as_mut().unwrap().cover_mm = rows[0].2 - 8.0 - rows[0].1 / 2.0;
    for &(n, diameter_mm, a_mm) in rows {
        layout.bottom.push(BarRow {
            n,
            diameter_mm,
            a_mm,
            material: ReinforcementMaterial::Gfrp {
                f_fu_mpa: 800.0,
                e_f_mpa: modulus,
                t_g_c: None,
                model: FrpModel::Saafi,
            },
        });
    }
    p
}

fn cold_flexure(p: &Project) -> BendingTrace {
    let mesh = p.section().unwrap().mesh(0.025);
    AciFlexure::new(p, &mesh)
        .unwrap()
        .trace(0, &vec![20.0; mesh.nodes.len()], Bending::Sagging)
        .unwrap()
}

fn step<'a>(steps: &'a [TraceStep], name: &str) -> &'a TraceStep {
    steps
        .iter()
        .find(|s| s.quantity == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn check(actual: f64, expected: f64) {
    // Peak relative error 1.30796e-9 in the cold crushing moment over
    // all nine regressions. Bound the group at about 1.25 times that peak.
    let error = (actual / expected - 1.0).abs();
    assert!(
        error < 1.64e-9,
        "Calcina {actual}, reference {expected}, relative error {error:e}"
    );
}

#[test]
fn issue_1_whitney_slope_and_crushing_moment() {
    // Java resets β₁ to 0.85 and returns 303.011712 kN·m. ACI 440.11-22
    // Table 22.2.2.4.3 gives 0.80 at 35 MPa. Solve the Whitney quadratic.
    let trace = cold_flexure(&beam(35.0, 50000.0, &[(4, 20.0, 40.0)]));
    assert_eq!(trace.limit_state, Some(LimitState::ConcreteCrushing));
    check(step(&trace.steps, "whitney_beta_one").value, 0.80);
    check(
        step(&trace.steps, "neutral_axis_depth").value * 1000.0,
        97.78746613458658,
    );
    let moment = step(&trace.steps, "bending_resistance");
    assert_eq!(moment.unit, "N·m");
    check(moment.value / 1000.0, 293.86297212212276);
}

#[test]
fn issue_1_rupture_moment_uses_the_same_units_as_crushing() {
    // Java stores 13512.319675 kN·cm without dividing by 100. Its concrete
    // law and k_f(20) also differ. Use the independent PYRO-40 integration
    // for equilibrium, and R22.3.1.1(a,b) only for the commentary comparison.
    let trace = cold_flexure(&beam(35.0, 50000.0, &[(2, 16.0, 40.0)]));
    assert_eq!(trace.limit_state, Some(LimitState::GfrpRupture));
    let moment = step(&trace.steps, "bending_resistance");
    assert_eq!(moment.unit, "N·m");
    check(moment.value / 1000.0, 141.75585012825244);
    check(
        step(&trace.steps, "rupture_lower_bound").value / 1000.0,
        138.63537527966034,
    );
    let search = trace.convergence.unwrap();
    assert_eq!(search.max_iterations, 128);
    assert!((1..=search.max_iterations).contains(&search.iterations));
}

#[test]
fn issue_1_impossible_equilibrium_exits_within_the_search_budget() {
    // Java's while(iteration) has no iteration cap. This deliberately
    // discontinuous test law jumps across zero force without a root.
    let p = beam(35.0, 50000.0, &[(2, 16.0, 40.0)]);
    let mesh = p.section().unwrap().mesh(0.025);
    let section = ReducedSection::from_isotherm(&mesh, &vec![20.0; mesh.nodes.len()], 500.0);
    let bars = p.longitudinal_bars().unwrap().map(|bar| BarLaw::Gfrp {
        bar,
        elastic_modulus: 50e9,
        tensile_strength: 800e6,
    });
    let calls = Cell::new(0);
    let result = solve_with_laws(
        &section,
        bars,
        0.003,
        |strain| {
            calls.set(calls.get() + 1);
            // Allow both initial bracket probes in addition to the bisections.
            assert!(
                calls.get() <= 130,
                "neutral axis search exceeded its budget"
            );
            CompressionBlock {
                stress: if strain < 0.002 { 0.0 } else { 35e6 },
                depth_factor: 0.8,
            }
        },
        Bending::Sagging,
    );
    assert_eq!(result, Err(EquilibriumError::DidNotConverge));
}

#[test]
fn issue_2_layer_index_is_not_a_bar_index() {
    // calculateDFs reads barList.get(1) from a one-bar second layer and
    // throws. The active area centroid is (2·460 + 419)/3 mm.
    let p = beam(35.0, 50000.0, &[(2, 16.0, 40.0), (1, 16.0, 81.0)]);
    let mesh = p.section().unwrap().mesh(0.025);
    let trace = Shear::aci(&p, &mesh)
        .unwrap()
        .trace(0, &vec![20.0; mesh.nodes.len()])
        .unwrap();
    check(
        step(&trace.directions[0].steps, "effective_depth").value * 1000.0,
        1339.0 / 3.0,
    );
    assert!(trace.point.resistance_n.unwrap() > 0.0);
}

#[test]
fn issue_3_compatibility_uses_each_layers_own_depth() {
    // Java uses d = 460 mm for both stresses, giving 197.431648 kN·m.
    // §§22.2.1.1–2 and 20.2.2.1: f_i = E ε_cu (d_i/c − 1) in tension.
    let p = beam(28.0, 50000.0, &[(4, 10.0, 40.0), (4, 10.0, 70.0)]);
    let trace = cold_flexure(&p);
    assert_eq!(trace.limit_state, Some(LimitState::ConcreteCrushing));
    let c = 75.72700318383706;
    check(step(&trace.steps, "neutral_axis_depth").value * 1000.0, c);
    let stresses: Vec<_> = trace
        .steps
        .iter()
        .filter(|s| s.quantity == "bar_stress")
        .collect();
    let (layers, remainder) = stresses.as_chunks::<4>();
    assert!(remainder.is_empty());
    assert_eq!(layers.len(), 2);
    for (layer, depth) in layers.iter().zip([460.0, 430.0]) {
        for bar in layer {
            check(-bar.value / 1e6, 150.0 * (depth / c - 1.0));
        }
    }
    check(
        trace.resistance.moment().unwrap() / 1000.0,
        190.00498203886426,
    );
}

#[test]
fn issue_4_longitudinal_modulus_changes_concrete_shear_and_point_p() {
    // Both Java runs give V_c = 48.325739 kN and h_eff = 140 mm.
    // R22.5.5.1(a,b) uses the supplied E_f. For P, (h − x_u)/3 governs.
    for (modulus, k_cr, vc, height) in [
        (
            50000.0,
            0.18120448781583157,
            50742.025666416026,
            133.42172359068303,
        ),
        (
            70000.0,
            0.21052960038016266,
            58953.828985118496,
            128.28815274995677,
        ),
    ] {
        let p = beam(28.0, modulus, &[(4, 20.0, 80.0)]);
        let mesh = p.section().unwrap().mesh(0.025);
        let trace = Shear::aci(&p, &mesh)
            .unwrap()
            .trace(0, &vec![20.0; mesh.nodes.len()])
            .unwrap();
        let steps = &trace.directions[0].steps;
        check(step(steps, "k_cr").value, k_cr);
        check(step(steps, "v_c").value, vc);
        check(
            step(steps, "effective_tension_height").value * 1000.0,
            height,
        );
    }
}

#[test]
fn issue_5_odd_number_of_hot_cells_cannot_shrink_later_frames() {
    // Java restores 285 + floor(3/2)·10 = 295 mm. At 5 mm per cell
    // the cut is 15 mm. Every frame starts from the original geometry.
    let p = beam(35.0, 50000.0, &[(4, 20.0, 40.0)]);
    let mesh = Mesh::rectangle(0.3, 0.5, 60, 20);
    let cold = vec![20.0; mesh.nodes.len()];
    let cut: Vec<_> = mesh
        .nodes
        .iter()
        .map(|[x, _]| (650.0 - 10000.0 * x).max(20.0))
        .collect();
    let method = Shear::aci(&p, &mesh).unwrap();
    let frames = [&cold, &cut, &cold];
    let series = method.series(&frames).unwrap();
    for (minute, width) in [300.0, 285.0, 300.0].into_iter().enumerate() {
        let trace = method.trace(minute, frames[minute]).unwrap();
        check(
            step(&trace.directions[0].steps, "web_width").value * 1000.0,
            width,
        );
        assert_eq!(trace.point.resistance_n, series.points[minute].resistance_n);
    }
    assert!(series.points[1].resistance_n.unwrap() < series.points[0].resistance_n.unwrap());
    assert_eq!(series.points[0].resistance_n, series.points[2].resistance_n);
}

#[test]
fn issue_6_concrete_table_interpolates_and_the_isotherm_preserves_the_cold_core() {
    // calculoDeKc returns 0.54 throughout [600,700). EC2 Table 3.1,
    // siliceous aggregate, interpolates from 0.45 to 0.30.
    for (t, factor) in [(600.0, 0.45), (650.0, 0.375), (700.0, 0.30)] {
        check(k_c(t, Aggregate::Siliceous), factor);
    }
    // The full-section mean is 320 °C, giving 0.85 in SCBEAM. Annex B.1
    // removes the bottom 100 mm and keeps the remaining concrete at f_ck.
    let mut p = beam(35.0, 50000.0, &[(4, 20.0, 40.0)]);
    let layout = p.reinforcement.as_mut().unwrap();
    layout.bottom[0].material = ReinforcementMaterial::Steel {};
    layout.stirrups = None;
    let mesh = p.section().unwrap().mesh(0.025);
    let field: Vec<_> = mesh.nodes.iter().map(|[_, y]| 620.0 - 1200.0 * y).collect();
    let trace = Isotherm500::new(&p, &mesh)
        .unwrap()
        .trace(1, &field, Bending::Sagging)
        .unwrap();
    check(
        step(&trace.steps, "retained_concrete_area").value,
        0.3 * 0.4,
    );
    check(step(&trace.steps, "concrete_block_stress").value, 35e6);
}

#[test]
fn issue_7_steel_stirrups_carry_shear_and_retain_their_own_material_laws() {
    // getFuerzaDeTensionActual returns zero for 's', and Vfv is zero.
    // EC2 Table 3.2a and Fig. 4.2a distinguish the tensile and proof curves.
    for (steel, strength, stiffness) in [
        (SteelType::HotRolled, 0.78, 0.60),
        (SteelType::ColdWorked, 0.67, 0.40),
    ] {
        check(k_s(500.0, SteelStrengthCurve::Tension(steel)), strength);
        check(k_es(500.0, steel), stiffness);
    }
    let mut p = beam(35.0, 50000.0, &[(4, 20.0, 40.0)]);
    let links = p.reinforcement.as_mut().unwrap().stirrups.as_mut().unwrap();
    links.material = ReinforcementMaterial::Steel {};
    links.f_fb_mpa = None;
    let mesh = p.section().unwrap().mesh(0.025);
    let method = Shear::aci(&p, &mesh).unwrap();
    // Two Ø8 legs at 150 mm, d = 460 mm. Keep the longitudinal GFRP cold.
    for (minute, temp, factor) in [(0, 20.0, 1.0), (1, 500.0, 0.57)] {
        let field: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[_, y]| if (y - 0.1).abs() < 0.03 { temp } else { 20.0 })
            .collect();
        let trace = method.trace(minute, &field).unwrap();
        let steps = &trace.directions[0].steps;
        check(step(steps, "hot_steel_stress").value, 500e6 * factor);
        check(
            step(steps, "v_s").value,
            32.0 * PI * 500.0 * factor * 460.0 / 150.0,
        );
    }
}
