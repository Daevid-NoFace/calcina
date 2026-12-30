//! Thermal comparisons during cooling. See docs/validation/parametric_fire/README.md.

use calcina_core::{
    fire::{Gas, GrowthRate, Parametric},
    material::Thermal,
    mesh::face,
    section::{DEFAULT_CONCRETE, DT, Exposure, Section, T_INITIAL},
    standards::ec2_2004::Ec2Concrete,
    thermal2d::solve,
};

/// EN 1992-1-2:2004 §3.3.3 upper limit, only for the published cases.
struct Upper(Ec2Concrete);

impl Thermal for Upper {
    fn k(&self, t: f64) -> f64 {
        let x = t.clamp(20., 1200.) / 100.;
        2. - 0.2451 * x + 0.0107 * x * x
    }
    fn rho(&self, t: f64) -> f64 {
        self.0.rho(t)
    }
    fn cp(&self, t: f64) -> f64 {
        self.0.cp(t)
    }
    fn cp_spent(&self, t: f64) -> f64 {
        self.0.cp_spent(t)
    }
}

const DIMIA: Upper = Upper(Ec2Concrete {
    rho_20: 2400.,
    moisture: 100. * 46. / 2400.,
});
const DATA: &str = include_str!("../../../docs/validation/parametric_fire/dimia.csv");

/// Γ = 1. Stay just above the regime jump at 15 min, as in fire.rs.
fn gas(heating_min: usize) -> Gas {
    let q = (heating_min as f64 / 0.3).max(50.0001);
    Gas::Parametric(Parametric::new(0.04, 1160., q, GrowthRate::Fast).unwrap())
}

/// Half section with the symmetry plane on the right and insulation on top.
/// Coordinates [m] are in the CSV order (Figure 5 inset, mirrored).
const BARS: [(f64, f64); 5] = [
    (0.038, 0.038),
    (0.150, 0.038),
    (0.038, 0.150),
    (0.038, 0.262),
    (0.150, 0.262),
];

fn column_section(half: bool) -> Section {
    let mut edges = Section::rect(if half { 0.15 } else { 0.30 }, 0.30)
        .unwrap()
        .edges()
        .to_vec();
    if half {
        edges[face::RIGHT].exposure = Exposure::Adiabatic;
    }
    edges[face::TOP].exposure = Exposure::Adiabatic;
    Section::new(edges).unwrap()
}

fn column(material: &impl Thermal, heating: usize, cell: f64, dt: f64) -> Vec<[f64; 5]> {
    column_width(material, heating, cell, dt, true)
}

fn column_width(
    material: &impl Thermal,
    heating: usize,
    cell: f64,
    dt: f64,
    half: bool,
) -> Vec<[f64; 5]> {
    let section = column_section(half);
    let mesh = section.mesh(cell);
    let locations = BARS.map(|(x, y)| mesh.locate(x, y).unwrap());
    let per_minute = (60. / dt) as usize;
    let end = if heating == 15 { 480 } else { 600 };
    let mut bars = vec![[T_INITIAL; 5]];
    solve(
        &mesh,
        material,
        T_INITIAL,
        &section.boundaries_for(gas(heating)),
        dt,
        end * per_minute,
        |step, field| {
            if step.is_multiple_of(per_minute) {
                bars.push(locations.map(|(tri, w)| mesh.eval(field, tri, w)));
            }
        },
    )
    .unwrap();
    bars
}

/// Rows for one fire in time order, with nodes in the order of BARS.
fn readings(heating: usize) -> impl Iterator<Item = (usize, [f64; 5])> {
    DATA.lines().skip(1).filter_map(move |line| {
        let mut row = line.split(',');
        if row.next().unwrap().parse::<usize>().unwrap() != heating {
            return None;
        }
        let minute = row.next().unwrap().parse().unwrap();
        let values = std::array::from_fn(|_| row.next().unwrap().parse().unwrap());
        assert!(row.next().is_none());
        Some((minute, values))
    })
}

/// Maximum absolute discrepancy [°C] for each bar, including the corner outlier.
fn errors(bars: &[[f64; 5]], heating: usize) -> ([f64; 5], f64) {
    let mut by_bar = [0_f64; 5];
    let mut sum = 0.;
    let mut count = 0;
    let mut after = 0_f64;
    let fire = gas(heating);
    for (minute, reference) in readings(heating) {
        for (i, t) in bars[minute].iter().enumerate() {
            let error = (t - reference[i]).abs();
            assert!(error.is_finite());
            by_bar[i] = by_bar[i].max(error);
            if fire.temperature(minute as f64 * 60.) <= 20. {
                after = after.max(error);
            }
            sum += error;
            count += 1;
        }
    }
    assert_eq!(count, if heating == 15 { 45 } else { 60 });
    eprintln!(
        "{heating} min: maxima {by_bar:.2?} °C, mean absolute error {:.3} °C",
        sum / count as f64
    );
    eprintln!("after gas returns to ambient: {after:.3} °C");
    (by_bar, after)
}

fn check_column(
    material: &impl Thermal,
    heating: usize,
    limits: [f64; 5],
    ambient_limit: f64,
) -> Vec<[f64; 5]> {
    let bars = column(material, heating, 0.01, DT);
    let (measured, after) = errors(&bars, heating);
    assert!(
        after < ambient_limit,
        "{heating} min: {after} °C after gas cooling"
    );
    for (i, limit) in limits.into_iter().enumerate() {
        assert!(measured[i] < limit, "bar {i}, {heating} min: {measured:?}");
    }
    for i in [0, 4] {
        let (minute, peak) = bars
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[i].total_cmp(&b.1[i]))
            .unwrap();
        eprintln!("bar {i}: {:.1} °C at {minute} min", peak[i]);
        assert!(minute > heating);
        if i == 4 {
            assert!(gas(heating).temperature(minute as f64 * 60.) <= 20.);
        }
    }
    bars
}

#[test]
fn dimia_15_minute_fire() {
    // Max errors [°C] in CSV order: 37.54, 23.41, 22.40, 21.06, 15.56. After gas cooling: 15.56.
    check_column(&DIMIA, 15, [47., 29.3, 28., 26.4, 19.5], 19.5);
    // Defaults: 11.78, 8.93, 6.42, 5.79, 10.64. After gas cooling: 10.64.
    check_column(&DEFAULT_CONCRETE, 15, [14.8, 11.2, 8.1, 7.3, 13.4], 13.4);
}

#[test]
fn dimia_180_minute_fire_with_unresolved_corner_discrepancy() {
    // Max errors [°C]: 208.20, 26.42, 20.01, 24.86, 43.70. After gas cooling: 119.65.
    // Node 121 is a regression check only. Figure 6 is not reproduced there.
    let bars = check_column(&DIMIA, 180, [260.3, 33.1, 25.1, 31.1, 54.7], 149.6);
    // Independent finite volumes, 2 mm / 0.75 s, homogeneous concrete.
    // Reproduce with docs/validation/parametric_fire/corner_fv.rs.
    // Absolute differences [°C]: 2.194, 1.403, 0.949 and 0.129.
    for (minute, reference, limit) in [
        (30, 317.92, 2.75),
        (45, 442.33, 1.76),
        (60, 533.33, 1.19),
        (120, 754.33, 0.17),
    ] {
        let error = (bars[minute][0] - reference).abs();
        assert!(error < limit, "FV comparison at {minute} min: {error} °C");
    }
    // Defaults: 196.00, 23.50, 20.25, 20.66, 28.76. After gas cooling: 125.51.
    check_column(&DEFAULT_CONCRETE, 180, [245., 29.4, 25.4, 25.9, 36.], 157.);
}

/// Diagnostic only. Scan all nodes without changing the published bar locations.
#[test]
#[ignore = "location sensitivity for Figures 5 and 6"]
fn dimia_location_scan() {
    let section = column_section(true);
    let mesh = section.mesh(0.005);
    let mut scores = Vec::new();
    for heating in [15, 180] {
        let mut reference = readings(heating)
            .map(|(m, values)| (m, values[0]))
            .peekable();
        let mut sum = vec![0.; mesh.nodes.len()];
        let mut count = 0;
        let end = if heating == 15 { 480 } else { 600 };
        solve(
            &mesh,
            &DIMIA,
            T_INITIAL,
            &section.boundaries_for(gas(heating)),
            DT,
            2 * end,
            |step, field| {
                if let Some(&(minute, target)) = reference.peek()
                    && step == 2 * minute
                {
                    for (error, t) in sum.iter_mut().zip(field) {
                        *error += (t - target).powi(2);
                    }
                    count += 1;
                    reference.next();
                }
            },
        )
        .unwrap();
        assert_eq!(count, if heating == 15 { 9 } else { 12 });
        scores.push(
            sum.into_iter()
                .map(|s| (s / f64::from(count)).sqrt())
                .collect::<Vec<_>>(),
        );
    }
    for score in &scores {
        let min_corner = mesh
            .nodes
            .iter()
            .zip(score)
            .filter(|([x, y], _)| (x - 0.038).hypot(y - 0.038) <= 0.008)
            .map(|(_, e)| *e)
            .reduce(f64::min)
            .unwrap();
        eprintln!("minimum RMS error inside the corner bar: {min_corner:.2} °C");
        let (best, _) = score
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        eprintln!(
            "best node [m] {:?}, RMS errors short {:.2} °C, long {:.2} °C",
            mesh.nodes[best], scores[0][best], scores[1][best]
        );
    }
}

fn max_change(a: &[[f64; 5]], b: &[[f64; 5]]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max)
}

#[test]
#[ignore = "mesh and time refinement"]
fn dimia_refinement() {
    for heating in [15, 180] {
        let coarse = column(&DIMIA, heating, 0.01, DT);
        let fine = column(&DIMIA, heating, 0.005, DT / 4.);
        errors(&fine, heating);
        // 5.864 °C across all five minute histories in each fire.
        let delta = max_change(&coarse, &fine);
        assert!(delta < 7.34, "{heating} min: {delta} °C");
        if heating == 180 {
            let full = column_width(&DIMIA, heating, 0.01, DT, false);
            // 0.826 °C over all minute histories on the 10 mm mesh.
            assert!(max_change(&coarse, &full) < 1.04);
            eprintln!(
                "full vs half {} °C, corner at 120 min {}",
                max_change(&coarse, &full),
                full[120][0]
            );
        }
    }
}

fn slab_peak(material: &impl Thermal, depth: f64, heating: usize) -> (f64, f64) {
    let section = Section::slab(depth).unwrap();
    let mesh = section.mesh(0.0025);
    // Integrate the linear temperature along the unexposed edge.
    let mut top: Vec<_> = mesh
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, p)| (p[1] - depth).abs() < 1e-10)
        .map(|(i, p)| (p[0], i))
        .collect();
    top.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut peak = (T_INITIAL, 0.);
    solve(
        &mesh,
        material,
        T_INITIAL,
        &section.boundaries_for(gas(heating)),
        DT,
        600,
        |step, field| {
            let t = top
                .windows(2)
                .map(|pair| {
                    let [(x, i), (y, j)] = [pair[0], pair[1]];
                    (y - x) * (field[i] + field[j]) / 2.
                })
                .sum::<f64>()
                / calcina_core::section::SLAB_STRIP;
            if t > peak.0 {
                peak = (t, step as f64 * DT / 60.);
            }
        },
    )
    .unwrap();
    peak
}

#[test]
#[ignore = "exploratory ACI sensitivity, incomplete published inputs"]
fn aci_sensitivity() {
    // Figures 58 and 59: exploratory peak differences [°C], lower then upper.
    // 90 mm: -23.1 / +11.9 (1.5%), -33.2 / +4.1 (3%).
    // 105 mm: -18.4 / +16.7 (1.5%), -27.8 / +9.5 (3%).
    for (depth, heating, reference) in [(0.090, 43, 220.5), (0.105, 60, 213.2)] {
        for moisture in [1.5, 3.] {
            let lower = Ec2Concrete {
                moisture,
                ..DEFAULT_CONCRETE
            };
            let low = slab_peak(&lower, depth, heating);
            let high = slab_peak(&Upper(lower), depth, heating);
            for (limit, (peak, minute)) in [("lower", low), ("upper", high)] {
                assert!(minute > heating as f64 && minute < 300.);
                eprintln!(
                    "{depth} m, {moisture}%, {limit}: {peak:.1} °C at {minute} min, difference {:+.1} °C",
                    peak - reference
                );
            }
        }
    }
}
