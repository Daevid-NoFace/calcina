//! Three-sided furnace tests, Abbasi & Hogg (2006), Figs. 10–11.
//! See docs/validation/frp for the sensor reconstruction and limitations.

use calcina_core::fire::Gas;
use calcina_core::section::{DEFAULT_CONCRETE, DT, Section, T_INITIAL};
use calcina_core::thermal2d::solve;
use serde::Deserialize;

#[derive(Deserialize)]
struct Measurements {
    /// Sampling times before failure [min].
    minutes: [usize; 8],
    /// Beam 1, 80 mm above the soffit at mid-width [°C].
    beam_1_concrete_c: [Option<f64>; 8],
    /// Peak across instrumented bars in beam 1 [°C].
    beam_1_max_bar_c: [f64; 8],
    /// Peak across instrumented bars in beam 2 [°C].
    beam_2_max_bar_c: [Option<f64>; 8],
}

fn sensors(cell_m: f64, dt_s: f64) -> (Vec<f64>, Vec<f64>) {
    let section = Section::rect(0.350, 0.400).unwrap();
    let mesh = section.mesh(cell_m);
    let steps_per_min = (60.0 / dt_s) as usize;
    let mut concrete = Vec::new();
    let mut bars = Vec::new();
    // Both specimens have the same section. The 2D model ignores reinforcement
    // in heat transfer and uses the ISO curve as a proxy for the BS 476 furnace.
    solve(
        &mesh,
        &DEFAULT_CONCRETE,
        T_INITIAL,
        &section.boundaries_for(Gas::Iso834),
        dt_s,
        120 * steps_per_min,
        |step, field| {
            if step.is_multiple_of(15 * steps_per_min) {
                concrete.push(mesh.interpolate(field, 0.175, 0.080).unwrap());
                // Figs. 1b and 5, outer and central bars x, y and z.
                let hottest = [0.075, 0.175, 0.275]
                    .into_iter()
                    .map(|x| mesh.interpolate(field, x, 0.075).unwrap())
                    .fold(f64::NEG_INFINITY, f64::max);
                bars.push(hottest);
            }
        },
    )
    .unwrap();
    (concrete, bars)
}

#[test]
fn compares_midspan_and_rebar_temperatures_before_failure() {
    let data: Measurements = serde_json::from_str(include_str!(
        "../../../docs/validation/frp/abbasi-hogg.json"
    ))
    .unwrap();
    assert_eq!(data.minutes, [15, 30, 45, 60, 75, 90, 105, 120]);
    let (concrete, bars) = sensors(0.010, DT);
    // Measured peak / mean absolute discrepancies [°C]: 58.73 / 38.74,
    // 45.81 / 21.68, 46.65 / 23.50. These bounds detect regressions only.
    for (name, predicted, measured, count, peak_limit, mean_limit) in [
        (
            "concrete 1",
            &concrete,
            data.beam_1_concrete_c,
            4,
            73.5,
            48.5,
        ),
        (
            "bars 1",
            &bars,
            data.beam_1_max_bar_c.map(Some),
            8,
            57.3,
            27.1,
        ),
        ("bars 2", &bars, data.beam_2_max_bar_c, 6, 58.4, 29.4),
    ] {
        assert_eq!(predicted.len(), data.minutes.len());
        let mut sum = 0.0;
        assert_eq!(measured.iter().flatten().count(), count);
        for ((minute, t), reference) in data.minutes.into_iter().zip(predicted).zip(measured) {
            if let Some(r) = reference {
                let delta = t - r;
                println!("{name} at {minute} min: {t:.2} vs {r} °C, Δ {delta:+.2} °C");
                assert!(
                    delta.abs() < peak_limit,
                    "{name} at {minute} min: {delta} °C"
                );
                sum += delta.abs();
            }
        }
        let mean = sum / count as f64;
        assert!(mean < mean_limit, "{name}: MAE {mean} °C");
    }
}

#[test]
#[ignore = "slow mesh and time refinement, run with --ignored"]
fn sensor_refinement() {
    let (concrete, bars) = sensors(0.010, DT);
    let (fine_concrete, fine_bars) = sensors(0.005, DT / 4.0);
    // Refinement changed temperatures by up to 1.03 °C and 3.61 °C.
    for (coarse, fine, bound) in [(concrete, fine_concrete, 1.30), (bars, fine_bars, 4.51)] {
        assert_eq!(coarse.len(), 8);
        assert_eq!(fine.len(), 8);
        for (t, refined) in coarse.iter().zip(fine) {
            assert!((t - refined).abs() < bound, "{t} vs {refined} °C");
        }
    }
}
