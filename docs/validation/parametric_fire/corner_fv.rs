//! Independent heating-only check of Dimia Figure 6. Run with rustc -O.
//! No Calcina mesh, gas curve, material code, time integrator or linear solver.

/// Conductivity [W/(m K)] and volumetric heat capacity [J/(m³ K)].
/// EN 1994-1-2:2005 §3.3.1, steel with density 7850 kg/m³.
fn steel(t: f64) -> (f64, f64) {
    let k = if t <= 800. { 54. - 0.0333 * t } else { 27.3 };
    let cp = if t <= 600. {
        425. + t * (0.773 + t * (-0.00169 + t * 0.00000222))
    } else if t <= 735. {
        666. + 13002. / (738. - t)
    } else if t <= 900. {
        545. + 17820. / (t - 731.)
    } else {
        650.
    };
    (k, 7850. * cp)
}

/// Same quantities for EC2 concrete, upper conductivity, 46 kg/m³ water.
fn concrete(t: f64) -> (f64, f64) {
    let x = t / 100.;
    let peak = 1470. + (46. / 24. - 1.5) * 550. / 1.5;
    let cp = if t <= 100. {
        900.
    } else if t <= 115. {
        peak
    } else if t <= 200. {
        peak + (1000. - peak) * (t - 115.) / 85.
    } else if t <= 400. {
        1000. + (t - 200.) / 2.
    } else {
        1100.
    };
    let rho = 2400.
        * (1.
            - 0.02 * ((t - 115.) / 85.).clamp(0., 1.)
            - 0.03 * ((t - 200.) / 200.).clamp(0., 1.)
            - 0.07 * ((t - 400.) / 800.).clamp(0., 1.));
    (2. - 0.2451 * x + 0.0107 * x * x, rho * cp)
}

/// Vertex-centred control volumes on the half section. Explicit Euler with
/// spacing [mm] and time step [s]. No flux at the symmetry plane or the top.
/// Only the heating branch of the long fire is needed through 120 min.
fn run(mm: f64, dt: f64, bars: bool, side: bool) {
    let h = mm / 1000.;
    let nx = (150. / mm).round() as usize + 1;
    let ny = 2 * nx - 1;
    let n = nx * ny;
    let centres = [
        (38., 38.),
        (150., 38.),
        (38., 150.),
        (38., 262.),
        (150., 262.),
    ];
    let mut t = vec![20.; n];
    let mut q = vec![0.; n];
    let mut k = vec![0.; n];
    let mut cap = vec![0.; n];
    let mut metal = vec![false; n];
    for (i, m) in metal.iter_mut().enumerate() {
        let x = (i % nx) as f64 * mm;
        let y = (i / nx) as f64 * mm;
        *m = bars
            && centres
                .iter()
                .any(|&(a, b)| (x - a).powi(2) + (y - b).powi(2) < 64.);
    }
    let per_min = (60. / dt).round() as usize;
    let sample = |v: &[f64], x: f64, y: f64| {
        let (x, y) = (x / mm, y / mm);
        let i = (x.floor() as usize).min(nx - 2);
        let j = y.floor() as usize;
        let a = x - i as f64;
        let b = y - j as f64;
        let row = |r: usize| v[r * nx + i] * (1. - a) + v[r * nx + i + 1] * a;
        (1. - b) * row(j) + b * row(j + 1)
    };
    println!("h={mm}, dt={dt}, bars={bars}, side={side}");
    for step in 1..=120 * per_min {
        let hours = (step as f64 - 0.5) * dt / 3600.;
        let gas = 20.
            + 1325.
                * (1.
                    - 0.324 * (-0.2 * hours).exp()
                    - 0.204 * (-1.7 * hours).exp()
                    - 0.472 * (-19. * hours).exp());
        let flux = |s: f64| {
            35. * (gas - s) + 0.7 * 5.67e-8 * ((gas + 273.15).powi(4) - (s + 273.15).powi(4))
        };
        for i in 0..n {
            (k[i], cap[i]) = if metal[i] {
                steel(t[i])
            } else {
                concrete(t[i])
            };
        }
        // Each interior face carries equal and opposite heat. Boundary
        // control volumes have half width on each boundary axis.
        q.fill(0.);
        for y in 0..ny {
            let wy = if y == 0 || y == ny - 1 { 0.5 } else { 1. };
            for x in 0..nx {
                let wx = if x == 0 || x == nx - 1 { 0.5 } else { 1. };
                let i = y * nx + x;
                let flow = |j: usize| 2. * k[i] * k[j] / (k[i] + k[j]) * (t[j] - t[i]);
                if x + 1 < nx {
                    let f = wy * flow(i + 1);
                    q[i] += f;
                    q[i + 1] -= f;
                }
                if y + 1 < ny {
                    let f = wx * flow(i + nx);
                    q[i] += f;
                    q[i + nx] -= f;
                }
                if y == 0 {
                    q[i] += wx * h * flux(t[i]);
                }
                if x == 0 && side {
                    q[i] += wy * h * flux(t[i]);
                }
                cap[i] *= wx * wy * h * h;
            }
        }
        for i in 0..n {
            t[i] += dt * q[i] / cap[i];
        }
        if step % per_min == 0 && [15, 30, 45, 60, 120].contains(&(step / per_min)) {
            let temps = centres.map(|(x, y)| sample(&t, x, y));
            println!("{} min: {temps:.2?}", step / per_min);
            if step == 120 * per_min {
                println!(
                    "diagonal 30/38/46/55/60 mm: {:.2?}",
                    [30., 38., 46., 55., 60.].map(|a| sample(&t, a, a))
                );
            }
        }
    }
}
fn main() {
    // Shorter steps for steel keep its Fourier number below 0.25.
    for (mm, plain_dt, steel_dt) in [(3., 1.5, 0.1), (2., 0.75, 0.05)] {
        run(mm, plain_dt, false, true);
        run(mm, steel_dt, true, true);
    }
    run(2., 0.75, false, false);
}
