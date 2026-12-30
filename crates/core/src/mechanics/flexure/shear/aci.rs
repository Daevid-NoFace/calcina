//! ACI CODE-440.11-22 one-way shear, zero axial load and no torsion.
//! The fire combination and hybrid rules are Calcina modelling assumptions.
//! See `docs/validation/frp/README.md` for the SI sources and hand checks.

use super::super::{ES, aci_flexure::AciFlexure};
use super::{
    Depths, Evidence, Field, Frame, InputError, Leg, Mesh, Outcome, PI, Project, Shear,
    SteelStrengthCurve, Stirrups, TraceStep, k_s_interpolation,
};
use crate::reinforcement::ReinforcementMaterial;
use crate::standards::{aci_440_11 as aci, frp};

const FIRE: &str = "calcina.gfrp_fire";
const HYBRID: &str = "calcina.hybrid_shear";

impl<'mesh> Shear<'mesh> {
    /// Prepare one-way shear for longitudinal GFRP, including mixed layouts.
    /// GFRP stirrups require the design strength of their bent portion at 20 °C.
    pub fn aci(project: &Project, mesh: &'mesh Mesh) -> Result<Self, InputError> {
        let flexure = AciFlexure::new(project, mesh)?.0;
        let method = Self::with_flexure(project, flexure);
        if let Some(links) = method.stirrups
            && let ReinforcementMaterial::Gfrp { e_f_mpa, .. } = links.material
        {
            let bend = links.f_fb_mpa.ok_or(InputError::MissingBendStrength)?;
            if !(bend * 1e6).is_finite() || !(e_f_mpa * 1e6).is_finite() {
                return Err(InputError::GfrpPropertyOverflow);
            }
        }
        Ok(method)
    }

    pub(super) fn aci_resistance(
        &self,
        frame: &Frame,
        depths: &Depths,
        t: Field,
        steps: &mut Evidence,
    ) -> Result<(Outcome, f64), Outcome> {
        let fc = self.flexure.materials.f_ck_mpa;
        let ec = aci::concrete_modulus(fc);
        let d = depths.d;
        let steel_links = self
            .stirrups
            .is_some_and(|s| matches!(s.material, ReinforcementMaterial::Steel {}));
        steps.record(|| {
            TraceStep::new(FIRE, "fire_strength_factor", 1.0, "")
                .with(
                    "hybrid",
                    f64::from(steel_links || frame.bars.iter().any(|b| b.tension_factor.is_some())),
                )
                .with("f_ck_mpa", fc)
        });
        steps.record(|| {
            TraceStep::new("aci_440_11.19_2_2_1_b", "concrete_modulus", ec, "Pa")
                .with("f_c_mpa", fc)
        });
        let x_cr = self.cracked_depth(frame, depths, ec, steps)?;
        let k_cr = (x_cr / d).clamp(0.0, 1.0);
        steps.record(|| {
            TraceStep::new("aci_440_11.r22_5_5_1", "k_cr", k_cr, "")
                .with("cracked_depth_m", x_cr)
                .with("d_m", d)
        });
        let original = self.flexure.reference_width;
        let bw = self
            .retained_width(frame, depths.from_top, x_cr, d)
            .min(original);
        steps.record(|| {
            TraceStep::new(FIRE, "web_width", bw, "m")
                .with("original_web_m", original)
                .with("cracked_depth_m", x_cr)
                .with("d_m", d)
        });

        // Compare forces per unit length, even when some legs have lost all strength.
        let force_per_m = if let Some(links) = self.stirrups {
            let y = depths.point_y(steps)?;
            let sum = self.leg_sum(links, y, t, steps, |leg, steps| {
                self.leg_force(links, &leg, steps)
            })?;
            let force = sum / (links.spacing_mm / 1000.0);
            steps.record(|| {
                TraceStep::new(FIRE, "transverse_force_per_spacing", force, "N/m")
                    .with("force_n", sum)
                    .with("spacing_mm", links.spacing_mm)
                    .with("legs", f64::from(links.legs))
            });
            force
        } else {
            0.0
        };
        let minimum = aci::minimum_transverse_stress(fc) * bw;
        let meets_minimum = self.stirrups.is_some() && force_per_m >= minimum;
        let lambda = aci::size_factor(d, meets_minimum);
        steps.record(|| {
            TraceStep::new(
                "aci_440_11.9_6_3_4",
                "minimum_transverse_force_per_spacing",
                minimum,
                "N/m",
            )
            .with("f_c_mpa", fc)
            .with("web_width_m", bw)
        });
        steps.record(|| {
            TraceStep::new("aci_440_11.table_22_5_5_1_3", "lambda_s", lambda, "")
                .with("d_mm", 1000.0 * d)
                .with("hot_force_n_per_m", force_per_m)
                .with("minimum_n_per_m", minimum)
                .with("meets_minimum", f64::from(meets_minimum))
        });
        let vc = aci::concrete_shear_stress(fc, k_cr, lambda) * bw * d;
        let links = force_per_m * d;
        let nominal = vc + links;
        let limit = aci::web_limit_stress(fc) * bw * d;
        steps.record(|| {
            TraceStep::new("aci_440_11.table_22_5_5_1", "v_c", vc, "N")
                .with("f_c_mpa", fc)
                .with("k_cr", k_cr)
                .with("lambda_s", lambda)
                .with("web_width_m", bw)
                .with("d_m", d)
        });
        steps.record(|| {
            let (clause, key) = if steel_links {
                (HYBRID, "v_s")
            } else {
                ("aci_440_11.22_5_8_5_3", "v_f")
            };
            TraceStep::new(clause, key, links, "N")
                .with("hot_force_n_per_m", force_per_m)
                .with("d_m", d)
        });
        steps.record(|| {
            TraceStep::new(
                if steel_links {
                    HYBRID
                } else {
                    "aci_440_11.22_5_1_1"
                },
                "v_n",
                nominal,
                "N",
            )
            .with("v_c_n", vc)
            .with("transverse_n", links)
        });
        steps.record(|| {
            TraceStep::new("aci_440_11.22_5_1_2", "web_limit", limit, "N")
                .with("f_c_mpa", fc)
                .with("web_width_m", bw)
                .with("d_m", d)
                .with("phi", 1.0)
        });
        // Let the common frame validator reject overflow before the cap can hide it.
        Ok(if !nominal.is_finite() || nominal <= limit {
            (Outcome::NominalShear, nominal)
        } else {
            (Outcome::WebLimit, limit)
        })
    }

    fn leg_force(&self, links: Stirrups, leg: &Leg, steps: &mut Evidence) -> f64 {
        let area = PI * (links.diameter_mm / 2000.0).powi(2);
        let stress = match links.material {
            ReinforcementMaterial::Gfrp { e_f_mpa, model, .. } => {
                let bend = links.f_fb_mpa.expect("validated bend strength") * 1e6;
                let kf = frp::k_f(leg.temperature, model);
                let ke = frp::k_e(leg.temperature, model);
                let hot_bend = bend * kf;
                let modulus = e_f_mpa * 1e6 * ke;
                let stress = aci::transverse_stress(hot_bend, modulus);
                steps.record(|| {
                    leg.at_p(TraceStep::new(FIRE, "hot_bend_strength", hot_bend, "Pa"))
                        .with("f_fb_pa", bend)
                        .with("k_f", kf)
                        .with("e_f_mpa", e_f_mpa)
                        .with("k_e", ke)
                        .with("saafi", f64::from(model == frp::FrpModel::Saafi))
                });
                steps.record(|| {
                    TraceStep::new("aci_440_11.20_2_2_6", "f_ft", stress, "Pa")
                        .with("leg", f64::from(leg.number))
                        .with("hot_bend_pa", hot_bend)
                        .with("hot_modulus_pa", modulus)
                        .with("strain_limit", aci::TRANSVERSE_STRAIN_LIMIT)
                });
                stress
            }
            ReinforcementMaterial::Steel {} => {
                let interpolation =
                    k_s_interpolation(leg.temperature, SteelStrengthCurve::ProofStress);
                let fyk = self.flexure.materials.f_yk_mpa * 1e6;
                let stress = fyk * interpolation.value;
                steps.record(|| {
                    leg.at_p(
                        TraceStep::new(super::LINKS, "hot_steel_stress", stress, "Pa")
                            .interpolated(interpolation),
                    )
                    .with("curve", 3.0)
                    .with("k_s", interpolation.value)
                    .with("f_yk_pa", fyk)
                    .with("gamma_s_fi", 1.0)
                });
                stress
            }
        };
        let force = area * stress;
        steps.record(|| {
            TraceStep::new(FIRE, "leg_force", force, "N")
                .with("leg", f64::from(leg.number))
                .with("area_m2", area)
                .with("stress_pa", stress)
        });
        force
    }

    // Zero first moment about the elastic neutral axis in the cracked section.
    // Divide by Ec throughout. Compression concrete is integrated on the
    // actual polygons, including any flanges, once per trial depth.
    fn cracked_depth(
        &self,
        frame: &Frame,
        depths: &Depths,
        ec: f64,
        steps: &mut Evidence,
    ) -> Result<f64, Outcome> {
        let section = frame.section.as_ref().expect("retained concrete");
        let inward = depths.inward();
        let mut bars = Vec::new();
        let mut hi = depths.h;
        for (index, (bar, hot)) in self.flexure.bars.iter().zip(&frame.bars).enumerate() {
            let depth = inward * (bar.geometry.xy[1] - depths.face_y);
            let area = PI * (bar.geometry.diameter / 2.0).powi(2);
            let (modulus, steel) = match bar.geometry.material {
                ReinforcementMaterial::Steel {} => (ES, true),
                ReinforcementMaterial::Gfrp { e_f_mpa, .. } => (e_f_mpa * 1e6, false),
            };
            let tensile = if hot.base_factor > 0.0 {
                area * (modulus * hot.modulus_factor / ec)
            } else {
                0.0
            };
            // Subtract the concrete displaced by retained steel. GFRP in compression
            // contributes no stiffness beyond the gross concrete section.
            let compressed = if steel {
                tensile - if hot.in_retained_concrete { area } else { 0.0 }
            } else {
                0.0
            };
            steps.record(|| {
                TraceStep::new(FIRE, "transformed_tension_area", tensile, "m²")
                    .with("bar", index as f64)
                    .with("depth_m", depth)
                    .with("temperature_c", hot.temperature)
                    .with("area_m2", area)
                    .with("modulus_pa", modulus)
                    .with("k_e", hot.modulus_factor)
                    .with("compression_area_m2", compressed)
            });
            bars.push((depth, tensile, compressed));
            hi = hi.max(depth);
        }
        let mut scratch = Vec::new();
        let mut lo = 0.0;
        let mut x = hi / 2.0;
        for _ in 0..60 {
            let concrete =
                section.compression_moments(depths.face_y, x, depths.from_top, &mut scratch);
            let mut residual = concrete.area * x - inward * concrete.first_moment[1];
            let mut absolute = residual.abs();
            // The moving boundary carries zero stress, so the derivative
            // equals the transformed area. Fall back to bisection at a kink.
            let mut slope = concrete.area;
            for &(depth, tensile, compressed) in &bars {
                let area = if depth > x { tensile } else { compressed };
                let moment = area * (x - depth);
                residual += moment;
                absolute += moment.abs();
                slope += area;
            }
            if absolute > 0.0 && residual.abs() <= 1e-12 * absolute {
                steps.record(|| {
                    TraceStep::new(FIRE, "cracked_depth", x, "m")
                        .with("relative_first_moment_residual", residual.abs() / absolute)
                        .with("compressed_concrete_area_m2", concrete.area)
                });
                return Ok(x);
            }
            if residual > 0.0 {
                hi = x;
            } else {
                lo = x;
            }
            let next = x - residual / slope;
            x = if lo < next && next < hi {
                next
            } else {
                (lo + hi) / 2.0
            };
        }
        Err(Outcome::CrackedEquilibrium)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::history::parametric_fire;
    use crate::mechanics::shear::{DirectionTrace, FailureTime};
    use crate::mechanics::{Bending, ThermalHistory};
    use crate::project::Shape;

    fn beam() -> Project {
        Project::from_json(
            r#"{
            "version":3,"section":{"rect":{"b":300,"h":500}},"fire":"iso834","duration_min":1,
            "actions":{"m_ed_fi_knm":50,"v_ed_fi_kn":110},
            "reinforcement":{"bottom":[{"n":4,"diameter_mm":20,"a_mm":40,
                "material":{"type":"gfrp","f_fu_mpa":1000,"e_f_mpa":50000,"model":"saafi"}}],
            "stirrups":{"diameter_mm":8,"spacing_mm":150,"legs":2,"cover_mm":26,"f_fb_mpa":300,
                "material":{"type":"gfrp","f_fu_mpa":900,"e_f_mpa":50000,"model":"saafi"}}}
        }"#,
        )
        .unwrap()
    }

    fn step<'a>(dir: &'a DirectionTrace, key: &str) -> &'a TraceStep {
        dir.steps.iter().find(|s| s.quantity == key).unwrap()
    }

    fn check(value: f64, expected: f64) {
        // Peak relative error 8.89e-16 across the independent hand checks.
        let error = (value / expected - 1.0).abs();
        assert!(error < 1.12e-15, "{value} vs {expected}: {error}");
    }

    fn asymmetric(mesh: &Mesh) -> Vec<f64> {
        mesh.nodes
            .iter()
            .map(|[x, _]| 75.0 + 2500.0 * x / 3.0)
            .collect()
    }

    #[test]
    fn cold_and_hot_hand_checks_change_both_leg_limit_and_size_branch() {
        let p = beam();
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Shear::aci(&p, &mesh).unwrap();
        let cold = vec![20.0; mesh.nodes.len()];
        let hot = asymmetric(&mesh);
        // R22.5.5.1(a,b), A_f = 400π mm². Cold 0.005 E_f governs both legs.
        let reference = method.trace(0, &cold).unwrap();
        let dir = &reference.directions[0];
        assert_eq!(dir.outcome, Outcome::NominalShear);
        check(step(dir, "k_cr").value, 0.17122045901630756);
        check(step(dir, "lambda_s").value, 1.0);
        check(step(dir, "f_ft").value, 250e6);
        check(step(dir, "v_c").value, 54355.645948496014);
        check(step(dir, "v_f").value, 77073.73976806959);
        check(reference.point.resistance_n.unwrap(), 131429.3857165656);

        // T(P) = 100 and 300 °C. Mean longitudinal k_E = 0.75. Both bends
        // govern and 16π(225 + 75) N falls below 0.35·300·150 N.
        let trace = method.trace(1, &hot).unwrap();
        let dir = &trace.directions[0];
        let temperatures = trace.point.leg_temperatures.sagging.unwrap();
        let stresses: Vec<_> = dir.steps.iter().filter(|s| s.quantity == "f_ft").collect();
        assert_eq!(stresses.len(), 2);
        for (i, temp, stress) in [(0, 100.0, 225e6), (1, 300.0, 75e6)] {
            check(temperatures[i], temp);
            check(stresses[i].value, stress);
        }
        check(step(dir, "effective_tension_height").value, 0.1);
        check(step(dir, "k_cr").value, 0.15015399656371609);
        check(step(dir, "lambda_s").value, 0.8391813582966892);
        check(step(dir, "v_c").value, 41863.88002448204);
        check(step(dir, "v_f").value, 46244.24386084175);
        check(trace.point.resistance_n.unwrap(), 88108.12388532379);
        let series = method.series(&[cold, hot]).unwrap();
        let Some(FailureTime::Failed { minute }) = series.failure else {
            panic!("expected crossing of 110 kN");
        };
        check(minute, 0.49466208532992123);
    }

    #[test]
    fn steel_legs_use_individual_proof_stresses_and_full_depth() {
        let mut p = beam();
        let links = p.reinforcement.as_mut().unwrap().stirrups.as_mut().unwrap();
        links.material = ReinforcementMaterial::Steel {};
        links.f_fb_mpa = None;
        links.theta_deg = 30.0;
        let mesh = p.section().unwrap().mesh(0.025);
        let trace = Shear::aci(&p, &mesh)
            .unwrap()
            .trace(1, &asymmetric(&mesh))
            .unwrap();
        let dir = &trace.directions[0];
        // EC2 curve 3 at 100 and 300 °C, V_s = 16π(500+400)·460/150 N.
        check(step(dir, "lambda_s").value, 1.0);
        check(step(dir, "v_c").value, 49886.57053757054);
        check(step(dir, "v_s").value, 138732.73158252527);
        check(trace.point.resistance_n.unwrap(), 188619.30212009582);
        assert_eq!(step(dir, "v_s").clause, HYBRID);
    }

    #[test]
    fn hot_modulus_can_limit_legs_and_zero_stress_keeps_concrete_shear() {
        let mut p = beam();
        let links = p.reinforcement.as_mut().unwrap().stirrups.as_mut().unwrap();
        links.f_fb_mpa = Some(450.0);
        let mesh = Mesh::rectangle(0.3, 0.5, 12, 20);
        let method = Shear::aci(&p, &mesh).unwrap();
        let warm = method.trace(1, &vec![200.0; mesh.nodes.len()]).unwrap();
        // 0.005 × 50 GPa × 0.75 < 450 MPa × 0.5.
        check(step(&warm.directions[0], "f_ft").value, 187.5e6);
        let hot: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[_, y]| if (y - 0.1).abs() < 0.03 { 420.0 } else { 20.0 })
            .collect();
        let trace = method.trace(1, &hot).unwrap();
        let dir = &trace.directions[0];
        assert_eq!(step(dir, "v_f").value, 0.0);
        check(step(dir, "lambda_s").value, 0.8391813582966892);
        check(trace.point.resistance_n.unwrap(), 45614.24479815281);
    }

    #[test]
    fn loss_of_the_outer_layer_moves_point_p_with_the_ultimate_axis() {
        let mut p = beam();
        let rows = &mut p.reinforcement.as_mut().unwrap().bottom;
        let mut inner = rows[0];
        inner.n = 2;
        inner.a_mm = 100.0;
        rows.push(inner);
        let mesh = Mesh::rectangle(0.3, 0.5, 12, 20);
        let method = Shear::aci(&p, &mesh).unwrap();
        let cold = method.trace(0, &vec![20.0; mesh.nodes.len()]).unwrap();
        check(step(&cold.directions[0], "effective_depth").value, 0.44);
        // The outer layer reaches Saafi's cutoff. Both layers remain inside
        // the concrete. The inner layer alone now defines d = 400 mm.
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[_, y]| if *y < 0.06 { 420.0 } else { 20.0 + 300.0 * y })
            .collect();
        let flexure = AciFlexure::new(&p, &mesh)
            .unwrap()
            .trace(1, &t, Bending::Sagging)
            .unwrap();
        let x_u = flexure
            .steps
            .iter()
            .find(|s| s.quantity == "neutral_axis_depth")
            .unwrap()
            .value;
        let trace = method.trace(1, &t).unwrap();
        let dir = &trace.directions[0];
        check(step(dir, "effective_depth").value, 0.4);
        assert!((step(dir, "cracked_depth").value - x_u).abs() > 0.001);
        let y = (0.5 - x_u) / 3.0;
        assert!((step(dir, "effective_tension_height").value - y).abs() < 1e-12);
        for temp in trace.point.leg_temperatures.sagging.unwrap() {
            assert!((temp - (20.0 + 300.0 * y)).abs() < 1e-10);
        }
    }

    #[test]
    fn lateral_cut_changes_cracked_section_and_concrete_shear_without_links() {
        let mut p = beam();
        p.reinforcement.as_mut().unwrap().stirrups = None;
        let mesh = Mesh::rectangle(0.3, 0.5, 12, 20);
        let method = Shear::aci(&p, &mesh).unwrap();
        // 620 to 20 °C over the first 25 mm removes exactly 5 mm of width.
        let t: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, _]| if *x == 0.0 { 620.0 } else { 20.0 })
            .collect();
        let trace = method.trace(1, &t).unwrap();
        let dir = &trace.directions[0];
        check(step(dir, "web_width").value, 0.295);
        check(step(dir, "cracked_depth").value, 0.07936334852783844);
        check(trace.point.resistance_n.unwrap(), 45196.80601313142);
        assert!(trace.point.leg_temperatures.sagging.is_none());
    }

    #[test]
    fn transformed_section_counts_only_extra_compression_steel_stiffness() {
        let mut p = beam();
        let r = p.reinforcement.as_mut().unwrap();
        r.stirrups = None;
        let mut top = r.bottom[0];
        top.n = 2;
        top.diameter_mm = 12.0;
        top.material = ReinforcementMaterial::Steel {};
        r.top.push(top);
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Shear::aci(&p, &mesh).unwrap();
        let trace = method.trace(0, &vec![20.0; mesh.nodes.len()]).unwrap();
        // 150x² + 72π(n_s−1)(x−40) + 400π n_f (x−460) = 0 in mm.
        check(
            step(&trace.directions[0], "cracked_depth").value,
            0.076_585_372_311_895_6,
        );
        check(trace.point.resistance_n.unwrap(), 44354.003689067984);
    }

    #[test]
    fn flange_contributes_to_cracked_stiffness_and_web_limits_nominal_shear() {
        let mut p = beam();
        p.section = Shape::Tee {
            bf: 600.0,
            hf: 100.0,
            bw: 300.0,
            h: 500.0,
        };
        p.reinforcement
            .as_mut()
            .unwrap()
            .stirrups
            .as_mut()
            .unwrap()
            .spacing_mm = 10.0;
        let mesh = p.section().unwrap().mesh(0.025);
        let trace = Shear::aci(&p, &mesh)
            .unwrap()
            .trace(0, &vec![20.0; mesh.nodes.len()])
            .unwrap();
        let dir = &trace.directions[0];
        check(step(dir, "cracked_depth").value, 0.05724290481894864);
        check(step(dir, "web_width").value, 0.3);
        assert_eq!(dir.outcome, Outcome::WebLimit);
        check(trace.point.resistance_n.unwrap(), 828000.0);
        assert!(step(dir, "v_n").value > step(dir, "web_limit").value);
    }

    #[test]
    fn one_metre_slab_and_complete_loss_of_reinforcement_or_concrete() {
        let mut p = beam();
        p.section = Shape::Slab { h: 500.0 };
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Shear::aci(&p, &mesh).unwrap();
        let trace = |temp| method.trace(0, &vec![temp; mesh.nodes.len()]).unwrap();
        let cold = trace(20.0);
        check(step(&cold.directions[0], "web_width").value, 1.0);
        check(cold.point.resistance_n.unwrap(), 216620.00651634304);
        for (temp, outcome) in [
            (400.0, Outcome::NoTensionReinforcement),
            (501.0, Outcome::NoConcrete),
        ] {
            let hot = trace(temp);
            assert_eq!(hot.point.resistance_n, Some(0.0));
            assert_eq!(hot.directions[0].outcome, outcome);
        }
    }

    #[test]
    fn bend_strength_is_required_only_for_shear_with_gfrp_links() {
        let mut p = beam();
        p.reinforcement
            .as_mut()
            .unwrap()
            .stirrups
            .as_mut()
            .unwrap()
            .f_fb_mpa = None;
        let mesh = p.section().unwrap().mesh(0.025);
        assert!(AciFlexure::new(&p, &mesh).is_ok());
        assert!(matches!(
            Shear::aci(&p, &mesh),
            Err(InputError::MissingBendStrength)
        ));
        assert!(matches!(
            Shear::new(&p, &mesh),
            Err(InputError::UnsupportedGfrp)
        ));
    }

    #[test]
    fn missing_point_p_blocks_envelope_and_interpolation_but_keeps_other_sign() {
        let mut p = beam();
        let r = p.reinforcement.as_mut().unwrap();
        let ReinforcementMaterial::Gfrp { ref mut model, .. } = r.bottom[0].material else {
            unreachable!()
        };
        *model = frp::FrpModel::Bisby;
        r.top = r.bottom.clone();
        r.top[0].a_mm = 20.0;
        let mesh = p.section().unwrap().mesh(0.025);
        let t: Vec<_> = mesh.nodes.iter().map(|p| 550.0 - 1000.0 * p[1]).collect();
        for m in [None, Some(0.0)] {
            p.actions.as_mut().unwrap().m_ed_fi_knm = m;
            let method = Shear::aci(&p, &mesh).unwrap();
            let trace = method.trace(1, &t).unwrap();
            assert_eq!(trace.point.resistance_n, None);
            assert_eq!(trace.directions[0].outcome, Outcome::NegativeCover);
            assert!(trace.directions[1].resistance_n.is_some());
            let series = method.series(&[vec![20.0; t.len()], t.clone()]).unwrap();
            assert_eq!(
                series.failure,
                Some(FailureTime::Indeterminate {
                    first_unknown_min: 1
                })
            );
        }
        p.actions.as_mut().unwrap().m_ed_fi_knm = Some(-1.0);
        let trace = Shear::aci(&p, &mesh).unwrap().trace(1, &t).unwrap();
        assert_eq!(trace.point.governing, Some(Bending::Hogging));
        check(trace.point.leg_temperatures.hogging.unwrap()[0], 100.0);
    }

    fn cooling(mut project: Project) -> Project {
        project.fire = parametric_fire();
        project.duration_min = 2;
        project
    }

    #[test]
    fn cooled_gfrp_links_keep_the_hot_factors() {
        let mut p = cooling(beam());
        // Saafi loses everything at 400 °C. Bisby keeps legs to report.
        let r = p.reinforcement.as_mut().unwrap();
        let links = &mut r.stirrups.as_mut().unwrap().material;
        for material in [&mut r.bottom[0].material, links] {
            let ReinforcementMaterial::Gfrp { model, .. } = material else {
                unreachable!()
            };
            *model = frp::FrpModel::Bisby;
        }
        let mesh = p.section().unwrap().mesh(0.025);
        let method = Shear::aci(&p, &mesh).unwrap();
        let [cold, hot] = [20.0, 400.0].map(|t| vec![t; mesh.nodes.len()]);
        assert_eq!(
            method.trace(0, &cold).unwrap_err(),
            InputError::MissingHistory
        );
        let mut history = ThermalHistory::new(p.fire);
        history.advance(&cold);
        history.advance(&hot);
        let trace = method.trace(2, history.advance(&cold)).unwrap();
        let bends: Vec<_> = trace.directions[0]
            .steps
            .iter()
            .filter(|s| s.quantity == "hot_bend_strength")
            .collect();
        assert_eq!(bends.len(), 2);
        for bend in bends {
            for (key, expected) in [
                ("temperature_c", 400.0),
                ("k_f", frp::k_f(400.0, frp::FrpModel::Bisby)),
                ("k_e", frp::k_e(400.0, frp::FrpModel::Bisby)),
            ] {
                let input = bend.inputs.iter().find(|i| i.quantity == key).unwrap();
                check(input.value, expected);
            }
        }
    }

    #[test]
    fn cooled_side_cut_keeps_the_narrow_web() {
        // Parametric mirror of the SCBEAM issue 5 case: 500 °C at 15 mm.
        let p = cooling(beam());
        let mesh = Mesh::rectangle(0.3, 0.5, 60, 20);
        let cold = vec![20.0; mesh.nodes.len()];
        let cut: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[x, _]| (650.0 - 10000.0 * x).max(20.0))
            .collect();
        let method = Shear::aci(&p, &mesh).unwrap();
        let mut history = ThermalHistory::new(p.fire);
        for (minute, (frame, width)) in [(&cold, 0.3), (&cut, 0.285), (&cold, 0.285)]
            .into_iter()
            .enumerate()
        {
            let trace = method.trace(minute, history.advance(frame)).unwrap();
            // Measured peak relative error 5.9e-15 from the width sweep.
            let got = step(&trace.directions[0], "web_width").value;
            assert!((got / width - 1.0).abs() < 7.4e-15, "{got} vs {width}");
        }
    }

    #[test]
    fn steel_in_removed_concrete_displaces_none_after_it_cools() {
        let mut p = cooling(beam());
        let r = p.reinforcement.as_mut().unwrap();
        r.stirrups = None;
        let mut top = r.bottom[0];
        top.n = 2;
        top.diameter_mm = 12.0;
        top.material = ReinforcementMaterial::Steel {};
        r.top.push(top);
        let mesh = p.section().unwrap().mesh(0.025);
        let cold = vec![20.0; mesh.nodes.len()];
        // 600 °C around the top bars at y = 460 mm only.
        let hot: Vec<_> = mesh
            .nodes
            .iter()
            .map(|[_, y]| if *y > 0.43 { 600.0 } else { 20.0 })
            .collect();
        let method = Shear::aci(&p, &mesh).unwrap();
        let mut history = ThermalHistory::new(p.fire);
        history.advance(&cold);
        history.advance(&hot);
        let trace = method.trace(2, history.advance(&cold)).unwrap();
        let bar = trace.directions[0]
            .steps
            .iter()
            .filter(|s| s.quantity == "transformed_tension_area")
            .find(|s| {
                s.inputs
                    .iter()
                    .any(|i| i.quantity == "modulus_pa" && i.value == ES)
            })
            .unwrap();
        let input = |key| bar.inputs.iter().find(|i| i.quantity == key).unwrap().value;
        assert_eq!(input("temperature_c"), 20.0);
        assert_eq!(input("k_e"), 1.0);
        // No deduction of the displaced concrete.
        check(
            input("compression_area_m2"),
            PI * 0.006_f64.powi(2) * ES / aci::concrete_modulus(30.0),
        );
    }
}
