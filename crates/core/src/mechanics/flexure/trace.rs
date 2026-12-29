//! Structured calculation evidence for a selected flexural result.

use std::f64::consts::PI;

use super::super::{Convergence, LimitState};
use crate::reinforcement::ReinforcementMaterial;
use crate::standards::ec2_2004::{
    Interpolation, SteelStrengthCurve, k_es_interpolation, k_s_interpolation,
};
use serde::Serialize;

use super::super::equilibrium::{LAMBDA, ULTIMATE_STRAIN};
use super::resistance::STANDARD_WIDTHS;
use super::{
    Bending, CurveSelection, Direction, ES, Flexure, Frame, LEVEL, Method, NARROWING_FACTOR,
    Resistance, TENSION_LIMIT, aci_flexure,
};

const REDUCTION: &str = "ec2_1_2.b_1_1";
const PROCEDURE: &str = "ec2_1_2.b_1_2";
const BLOCK: &str = "ec2_1_1.3_1_7";
const COMPATIBILITY: &str = "ec2_1_1.6_1";
const STEEL_CURVE: &str = "ec2_1_2.figure_4_2a";
const STEEL_MODULUS: &str = "ec2_1_2.table_3_2a";

/// Numeric input to a calculation step, in the unit implied by its key.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TraceInput {
    /// Stable quantity key with a unit suffix when needed.
    pub quantity: &'static str,
    /// Numeric input.
    pub value: f64,
}

/// A clause-linked calculation step with neutral keys, ready for presentation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TraceStep {
    /// Stable standard clause, figure or table key.
    pub clause: &'static str,
    /// Stable quantity key.
    pub quantity: &'static str,
    /// Result of this step.
    pub value: f64,
    /// Unit of the result, empty for dimensionless quantities.
    pub unit: &'static str,
    /// Inputs or context that explain the result.
    pub inputs: Vec<TraceInput>,
    /// Material lookup contributing to this step, if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolation: Option<Interpolation>,
}

impl TraceStep {
    pub(super) fn new(
        clause: &'static str,
        quantity: &'static str,
        value: f64,
        unit: &'static str,
    ) -> Self {
        Self {
            clause,
            quantity,
            value,
            unit,
            inputs: Vec::new(),
            interpolation: None,
        }
    }

    pub(super) fn interpolated(mut self, evidence: Interpolation) -> Self {
        self.interpolation = Some(evidence);
        self
    }

    pub(super) fn with(mut self, quantity: &'static str, value: f64) -> Self {
        self.inputs.push(TraceInput { quantity, value });
        self
    }
}

/// Calculation trace for one minute and bending direction.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BendingTrace {
    /// Elapsed time [min].
    pub minute: usize,
    /// Bending direction.
    pub bending: Bending,
    /// Resistance and status for the selected point.
    pub resistance: Resistance,
    /// Controlling material limit for a solved GFRP or hybrid section.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_state: Option<LimitState>,
    /// Numeric calculation steps.
    pub steps: Vec<TraceStep>,
    /// Final neutral axis search, only for a solved equilibrium.
    pub convergence: Option<Convergence>,
    /// Retained concrete rings [m], implicitly closed in mechanical coordinates.
    /// Empty for a fully removed section, absent for an undefined reduction.
    pub retained_contours_m: Option<Vec<Vec<[f64; 2]>>>,
    /// Compression block rings [m], absent without an equilibrium.
    pub compression_contours_m: Option<Vec<Vec<[f64; 2]>>>,
}

impl BendingTrace {
    pub(super) fn slab_lateral_exposure(minute: usize, bending: Bending, zones: bool) -> Self {
        Self {
            minute,
            bending,
            resistance: Resistance::SlabLateralExposure,
            limit_state: None,
            convergence: None,
            retained_contours_m: None,
            compression_contours_m: None,
            steps: vec![TraceStep::new(
                if zones { "ec2_1_2.b_2" } else { REDUCTION },
                "slab_adiabatic_laterals",
                0.0,
                "",
            )],
        }
    }
}

pub(super) fn build(
    method: &Flexure<'_>,
    minute: usize,
    bending: Bending,
    frame: &Frame,
    calculation: &Direction,
) -> BendingTrace {
    use TraceStep as S;
    let f_ck = method.materials.f_ck_mpa * 1e6;
    let f_yk = method.materials.f_yk_mpa * 1e6;
    let zones = frame.zones.is_some();
    let aci = matches!(method.method, Method::Aci { .. });
    let procedure = match method.method {
        Method::Isotherm500 => PROCEDURE,
        Method::Zones => "ec2_1_2.b_2",
        Method::Aci { .. } => "aci_440_11.22_3_1_1",
    };
    let compatibility = if aci {
        "aci_440_11.22_2_1_2"
    } else {
        COMPATIBILITY
    };
    let equilibrium = if aci {
        "aci_440_11.22_2_1_1"
    } else {
        COMPATIBILITY
    };
    let mut steps = if let (Some(profiles), Some(zones)) = (&method.zones, &frame.zones) {
        zones.trace(profiles)
    } else {
        vec![S::new(REDUCTION, "isotherm_temperature", LEVEL, "°C")]
    };
    if let Some(section) = &frame.section {
        steps.push(
            S::new(
                if aci { REDUCTION } else { procedure },
                "retained_concrete_area",
                section.area_moments().area,
                "m²",
            )
            .with("horizontal_scale", method.x_scale)
            .with(
                "slab_centreline_projection",
                f64::from(method.slab_profile.is_some() && !zones),
            ),
        );
    }
    let block = if let Method::Aci { beta, .. } = method.method {
        aci_flexure::concrete_steps(&mut steps, method, frame, calculation, bending, beta)
    } else {
        ec2_concrete_steps(&mut steps, frame, calculation, procedure, f_ck);
        BLOCK
    };
    if !aci || frame.bars.iter().any(|bar| bar.tension_factor.is_some()) {
        steps.extend([
            S::new(
                STEEL_CURVE,
                "tension_curve_strain_threshold",
                TENSION_LIMIT,
                "",
            ),
            S::new("ec2_1_1.3_2_7", "room_temperature_steel_modulus", ES, "Pa"),
            S::new(STEEL_CURVE, "steel_characteristic_strength", f_yk, "Pa"),
        ]);
    }
    if matches!(method.method, Method::Isotherm500) {
        steps.push(S::new(
            "ec2_1_2.table_b_1",
            "reference_width",
            method.reference_width,
            "m",
        ));
        if let Some(width) = method.width_limit() {
            for (class, minimum) in STANDARD_WIDTHS {
                steps.push(
                    S::new("ec2_1_2.table_b_1", "minimum_width", minimum, "m")
                        .with("class_min", f64::from(class))
                        .with("meets_width", f64::from(width >= minimum)),
                );
            }
        }
    }
    bar_steps(
        &mut steps,
        method,
        frame,
        calculation,
        if aci { "calcina.gfrp_fire" } else { procedure },
        compatibility,
    );
    let eq = calculation.result.as_ref().ok();
    if let Some(eq) = eq {
        steps.extend([
            S::new(
                compatibility,
                "neutral_axis_depth",
                eq.neutral_axis_depth,
                "m",
            )
            .with("compression_y_m", eq.compression_y),
            S::new(
                block,
                "compression_block_depth",
                eq.concrete.block.depth_factor * eq.neutral_axis_depth,
                "m",
            ),
            S::new(block, "compression_block_area", eq.concrete.area, "m²"),
            S::new(block, "concrete_force", eq.concrete.force, "N")
                .with("centroid_x_m", eq.concrete.centroid[0])
                .with("centroid_y_m", eq.concrete.centroid[1]),
            S::new(equilibrium, "force_residual", eq.force_residual, "N")
                .with("relative_force_residual", eq.relative_force_residual),
        ]);
    }
    let resistance = calculation.resistance(frame);
    if let Some(moment) = resistance.moment() {
        steps.push(S::new(procedure, "bending_resistance", moment, "N·m"));
    }
    BendingTrace {
        limit_state: eq.filter(|_| aci).map(|eq| eq.limit_state),
        convergence: eq.map(|eq| eq.convergence),
        retained_contours_m: frame.section.as_ref().map(|section| section.contours()),
        compression_contours_m: frame.section.as_ref().zip(eq).map(|(section, eq)| {
            section.compression_contours(
                eq.compression_y,
                eq.concrete.block.depth_factor * eq.neutral_axis_depth,
                bending == Bending::Sagging,
            )
        }),
        minute,
        bending,
        resistance,
        steps,
    }
}

fn ec2_concrete_steps(
    steps: &mut Vec<TraceStep>,
    frame: &Frame,
    calculation: &Direction,
    procedure: &'static str,
    f_ck: f64,
) {
    use TraceStep as S;
    let mut factor = S::new(BLOCK, "concrete_narrowing_factor", 1.0, "");
    if let Some(trigger) = &calculation.narrowing {
        factor.value = NARROWING_FACTOR;
        factor = factor
            .with("trigger_depth_m", trigger.depth)
            .with("extreme_width_m", trigger.edge_width)
            .with("max_compression_width_m", trigger.max_width);
    }
    let stress = f_ck * frame.concrete_factor() * factor.value;
    steps.extend([
        S::new("ec2_1_2.2_3", "fire_material_partial_factor", 1.0, ""),
        S::new("ec2_1_1.3_1_6", "alpha_cc", 1.0, ""),
        S::new(procedure, "concrete_characteristic_strength", f_ck, "Pa"),
        factor,
        S::new(BLOCK, "concrete_block_stress", stress, "Pa")
            .with("f_ck_pa", f_ck)
            .with("concrete_factor", frame.concrete_factor()),
        S::new(BLOCK, "block_depth_factor", LAMBDA, ""),
        S::new(
            "ec2_1_1.table_3_1",
            "ultimate_concrete_strain",
            ULTIMATE_STRAIN,
            "",
        ),
    ]);
}

fn bar_steps(
    steps: &mut Vec<TraceStep>,
    method: &Flexure<'_>,
    frame: &Frame,
    calculation: &Direction,
    procedure: &'static str,
    compatibility: &'static str,
) {
    use TraceStep as S;
    let f_yk = method.materials.f_yk_mpa * 1e6;
    for (i, ((bar, thermal), &curve)) in method
        .bars
        .iter()
        .zip(&frame.bars)
        .zip(&calculation.selections)
        .enumerate()
    {
        let bar_index = i as f64;
        let bar_area = PI * (bar.geometry.diameter / 2.0).powi(2);
        steps.extend([
            S::new(procedure, "bar_temperature", thermal.temperature, "°C")
                .with("bar", bar_index)
                .with("thermal_x_m", bar.geometry.thermal_xy[0])
                .with("thermal_y_m", bar.geometry.thermal_xy[1]),
            S::new(procedure, "bar_area", bar_area, "m²")
                .with("bar", bar_index)
                .with("x_m", bar.geometry.xy[0])
                .with("y_m", bar.geometry.xy[1])
                .with("diameter_m", bar.geometry.diameter),
        ]);
        if let ReinforcementMaterial::Gfrp {
            model,
            f_fu_mpa,
            e_f_mpa,
            ..
        } = bar.geometry.material
        {
            aci_flexure::gfrp_steps(steps, bar_index, thermal, model, f_fu_mpa, e_f_mpa);
        } else {
            let k_s = thermal.strength_factor(curve);
            let steel = method.materials.steel;
            let strength_curve = match curve {
                CurveSelection::Tension => SteelStrengthCurve::Tension(steel),
                CurveSelection::Proof | CurveSelection::Reverted => SteelStrengthCurve::ProofStress,
            };
            steps.extend([
                S::new(STEEL_CURVE, "steel_strength_factor", k_s, "")
                    .interpolated(k_s_interpolation(thermal.temperature, strength_curve))
                    .with("bar", bar_index)
                    .with("curve", curve.number(method.materials.steel))
                    .with("promoted", f64::from(curve != CurveSelection::Proof))
                    .with(
                        "reverted_to_curve_3",
                        f64::from(curve == CurveSelection::Reverted),
                    ),
                S::new(
                    STEEL_MODULUS,
                    "steel_modulus_factor",
                    thermal.modulus_factor,
                    "",
                )
                .interpolated(k_es_interpolation(thermal.temperature, steel))
                .with("bar", bar_index),
                S::new(
                    STEEL_MODULUS,
                    "reduced_steel_modulus",
                    ES * thermal.modulus_factor,
                    "Pa",
                )
                .with("bar", bar_index),
                S::new(
                    STEEL_CURVE,
                    "reduced_steel_yield_strength",
                    k_s * f_yk,
                    "Pa",
                )
                .with("bar", bar_index),
            ]);
        }
        if let Ok(eq) = &calculation.result {
            let state = eq.bars[i];
            let stress =
                S::new(compatibility, "bar_stress", state.stress, "Pa").with("bar", bar_index);
            steps.extend([
                S::new(compatibility, "bar_strain", state.strain, "").with("bar", bar_index),
                match bar.geometry.material {
                    ReinforcementMaterial::Steel {} => {
                        stress.with("yielded", f64::from(state.yielded))
                    }
                    ReinforcementMaterial::Gfrp { .. } => {
                        stress.with("at_rupture", f64::from(state.at_rupture))
                    }
                },
                S::new(compatibility, "bar_force", state.force, "N").with("bar", bar_index),
            ]);
        }
    }
}
