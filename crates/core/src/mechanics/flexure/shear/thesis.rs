//! Numerical comparisons with Martínez González (2021), §3.2.
//! Keep the fixtures inside the solver's test build. Project v3 cannot place
//! aligned rows at different depths or mix diameters within a single row.

use super::super::{LocatedBar, aci_flexure::AciFlexure};
use super::{Outcome, Shear};
use crate::mesh::Mesh;
use crate::project::{Fire, Project};
use crate::section::{DEFAULT_CONCRETE, DT, T_INITIAL};
use crate::standards::frp::FrpModel;
use crate::thermal2d::solve;
use serde::Deserialize;
use serde_json::json;

fn heated_section(project: &Project, cell_m: f64, dt_s: f64) -> (Mesh, Vec<f64>) {
    let section = project.section().unwrap();
    let mesh = section.mesh(cell_m);
    let solution = solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(project.fire.gas()),
        dt_s,
        project.duration_min as usize * (60.0 / dt_s) as usize,
        |_, _| {},
    )
    .unwrap();
    (mesh, solution.t)
}

fn moments_knm(cell_m: f64, dt_s: f64) -> [f64; 2] {
    let projects = [FrpModel::Saafi, FrpModel::Bisby].map(|model| {
        let input = json!({
            "version": 3, "section": {"rect": {"b": 305, "h": 533}},
            "fire": "astm_e119", "duration_min": 70, "materials": {"f_ck_mpa": 34.5},
            "reinforcement": {"bottom": [{
                "n": 4, "diameter_mm": 16, "a_mm": 58,
                "material": {"type": "gfrp", "f_fu_mpa": 620, "e_f_mpa": 44800, "model": model}
            }]}
        });
        Project::from_json(&input.to_string()).unwrap()
    });
    let (mesh, field) = heated_section(&projects[0], cell_m, dt_s);
    projects.map(|project| {
        let mut method = AciFlexure::new(&project, &mesh).unwrap();
        // Fig. 5 of Yu & Kodur aligns both rows at x = 58 to 247 mm.
        // Recompute the interpolation weights at each new centre.
        let bars = &mut method.0.bars;
        assert_eq!(bars.len(), 4);
        for i in 0..4 {
            let mut bar = bars[i].geometry;
            bar.xy[1] = 0.109;
            bar.thermal_xy = bar.xy;
            bars.push(LocatedBar::new(&mesh, i + 4, bar).unwrap());
        }
        method.point(70, &field).unwrap().sagging.moment().unwrap() / 1000.0
    })
}

#[test]
fn table_16_and_figure_26_at_70_minutes() {
    let [saafi, bisby] = moments_knm(0.010, DT);
    println!("70 min: Saafi {saafi:.3}, Bisby {bisby:.3} kN·m");
    // Historical differences with Saafi: -1.679 and -5.579 kN·m.
    for (reference, bound) in [(125.6, 2.10), (129.5, 6.98)] {
        let delta = saafi - reference;
        println!("vs {reference} kN·m: {delta:+.3} kN·m");
        assert!(delta.abs() < bound, "{saafi} vs {reference} kN·m");
    }
    // Changes on mesh and time refinement: +0.484 and +0.638 kN·m.
    assert!((saafi - 123.921).abs() < 0.61);
    assert!((bisby - 237.732).abs() < 0.80);
}

#[derive(Deserialize)]
struct Beam {
    beam: usize,
    /// Width and height [mm].
    section_mm: [u32; 2],
    /// Cover to the outside of the links [mm].
    cover_mm: f64,
    /// Diameters from left to right [mm].
    bars_mm: Vec<f64>,
    /// Stirrup diameter and spacing [mm].
    links_mm: [f64; 2],
    /// Fire exposure [min].
    minute: usize,
    /// Historical EC-2 column [kN].
    ec2_kn: f64,
    /// Historical Saafi column [kN].
    saafi_kn: f64,
}

impl Beam {
    fn project(&self, fire: Fire) -> Project {
        let [b, h] = self.section_mm;
        let [link, spacing] = self.links_mm;
        let diameter = self.bars_mm[0];
        let material = json!({"type": "gfrp", "f_fu_mpa": 800, "e_f_mpa": 50000, "model": "saafi"});
        // Only the sign selects bottom tension. There is no prescribed load.
        Project::from_json(
            &json!({
                "version": 3, "section": {"rect": {"b": b, "h": h}},
                "fire": fire, "duration_min": self.minute, "materials": {"f_ck_mpa": 25},
                "actions": {"m_ed_fi_knm": 1},
                "reinforcement": {
                    "bottom": [{"n": self.bars_mm.len(), "diameter_mm": diameter,
                        "a_mm": self.cover_mm + link + diameter / 2.0, "material": material}],
                    "stirrups": {"material": material, "diameter_mm": link, "spacing_mm": spacing,
                        "legs": 2, "cover_mm": self.cover_mm, "f_fb_mpa": 360}
                }
            })
            .to_string(),
        )
        .unwrap()
    }

    fn shear_kn(&self, fire: Fire, mesh: &Mesh, field: &[f64]) -> f64 {
        let mut method = Shear::aci(&self.project(fire), mesh).unwrap();
        // Beam 6 has a central Ø16 on the same axis as the two outer Ø20s.
        // Bar centres and hence the thermal interpolation weights are unchanged.
        if self.beam == 6 {
            method.flexure.bars[1].geometry.diameter = self.bars_mm[1] / 1000.0;
        }
        let trace = method.trace(self.minute, field).unwrap();
        let dir = &trace.directions[0];
        assert_eq!(dir.outcome, Outcome::NominalShear);
        let step = |key| dir.steps.iter().find(|s| s.quantity == key).unwrap().value;
        let temperatures = trace.point.leg_temperatures.sagging.unwrap();
        assert_eq!(temperatures.len(), 2);
        match self.beam {
            // Beam 6 crosses the hot minimum on switching fire curves.
            6 => assert_eq!(step("lambda_s") < 1.0, fire == Fire::Iso834),
            10 => {
                assert!(temperatures.iter().all(|t| *t > 400.0));
                assert_eq!(step("v_f"), 0.0);
            }
            _ => {}
        }
        let shear = trace.point.resistance_n.unwrap() / 1000.0;
        println!(
            "{fire:?} beam {}: {shear:.3} kN, Δ EC-2 {:+.3}, Δ Saafi {:+.3} kN, P {temperatures:.2?} °C, λ_s {:.4}",
            self.beam,
            shear - self.ec2_kn,
            shear - self.saafi_kn,
            step("lambda_s")
        );
        shear
    }
}

fn beams() -> [Beam; 12] {
    serde_json::from_str(include_str!(
        "../../../../../../docs/validation/frp/thesis-shear.json"
    ))
    .unwrap()
}

fn shears_kn(beams: &[Beam; 12], fire: Fire, cell_m: f64, dt_s: f64) -> [f64; 12] {
    let mut results = [0.0; 12];
    // Reinforcement does not enter the thermal problem. Solve each geometry once.
    for group in beams.chunk_by(|a, b| a.section_mm == b.section_mm && a.minute == b.minute) {
        let (mesh, field) = heated_section(&group[0].project(fire), cell_m, dt_s);
        for beam in group {
            results[beam.beam - 1] = beam.shear_kn(fire, &mesh, &field);
        }
    }
    results
}

#[test]
fn tables_17_and_18_at_the_reported_exposures() {
    let beams = beams();
    // Peak differences [kN] vs EC-2 / Saafi: 30.016 / 16.563 under E119,
    // 29.762 / 15.234 under ISO. Keep tighter checks on each computed row.
    let astm = [
        30.09, 35.23, 47.04, 45.17, 42.83, 64.05, 31.63, 34.03, 35.94, 41.90, 73.51, 99.57,
    ];
    let iso = [
        29.33, 34.51, 46.05, 44.24, 41.99, 58.04, 29.63, 32.06, 34.10, 41.64, 71.65, 98.24,
    ];
    for (fire, expected, ec2_bound, saafi_bound) in [
        (Fire::AstmE119, astm, 37.53, 20.71),
        (Fire::Iso834, iso, 37.21, 19.05),
    ] {
        let results = shears_kn(&beams, fire, 0.010, DT);
        for (i, beam) in beams.iter().enumerate() {
            assert_eq!(beam.beam, i + 1);
            let v = results[i];
            assert!((v - beam.ec2_kn).abs() < ec2_bound);
            assert!((v - beam.saafi_kn).abs() < saafi_bound);
            // Largest rounding error in the reported Calcina values: 0.00478 kN.
            assert!(
                (v - expected[i]).abs() < 0.006,
                "{fire:?} beam {}: {v} kN",
                beam.beam
            );
        }
    }
}

#[test]
#[ignore = "slow mesh and time refinement, run with --ignored"]
fn thesis_refinement() {
    let coarse = moments_knm(0.010, DT);
    let fine = moments_knm(0.005, DT / 4.0);
    println!("70 min: {coarse:.4?} vs {fine:.4?} kN·m");
    assert!((fine[0] - coarse[0]).abs() < 0.61);
    assert!((fine[1] - coarse[1]).abs() < 0.80);
    let beams = beams();
    let coarse = shears_kn(&beams, Fire::AstmE119, 0.010, DT);
    let fine = shears_kn(&beams, Fire::AstmE119, 0.005, DT / 4.0);
    // Peak change 2.991 kN for beam 3. Other rows changed by at most 1.143 kN.
    for (i, (v, refined)) in coarse.into_iter().zip(fine).enumerate() {
        let limit = if beams[i].beam == 3 { 3.74 } else { 1.43 };
        assert!(
            (v - refined).abs() < limit,
            "beam {}: {v} vs {refined} kN",
            beams[i].beam
        );
    }
}
