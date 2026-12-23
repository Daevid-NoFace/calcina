//! Mechanical comparison with F. Robert's JRC example, Tables 4.4.2–4.4.3.
use calcina_core::mechanics::{Bending, ReducedSection, SteelBar, solve};
use calcina_core::mesh::Mesh;
use calcina_core::reinforcement::{Bar, ReinforcementMaterial};
use calcina_core::standards::ec2_2004::{SteelStrengthCurve, SteelType, k_es, k_s};

const DATA: &str = include_str!("../../../docs/validation/ec2_mechanical/jrc_midspan.csv");

#[test]
fn jrc_midspan_at_120_minutes() {
    let [
        minute,
        width,
        depth,
        fck,
        fyk,
        diameter,
        centre,
        corner,
        force,
        lever,
        moment,
    ]: [f64; 11] = DATA
        .lines()
        .nth(1)
        .unwrap()
        .split(',')
        .map(|s| s.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert_eq!(minute, 120.0);
    // Only the reduced compression width and vertical bar depth enter uniaxial
    // bending. Put the origin at the tension row and prescribe its temperatures.
    let b = width / 1000.0;
    let mesh = Mesh::rectangle(b, depth / 1000.0, 2, 4);
    let section = ReducedSection::from_isotherm(&mesh, &vec![20.0; mesh.nodes.len()], 500.0);
    let steel = SteelType::HotRolled;
    let bars = [(0.0, corner), (b / 2.0, centre), (b, corner)].map(|(x, t)| {
        let xy = [x, 0.0];
        SteelBar {
            bar: Bar {
                material: ReinforcementMaterial::Steel {},
                xy,
                thermal_xy: xy,
                diameter: diameter / 1000.0,
            },
            elastic_modulus: 200e9 * k_es(t, steel),
            yield_strength: fyk * 1e6 * k_s(t, SteelStrengthCurve::Tension(steel)),
        }
    });
    let eq = solve(&section, &bars, fck * 1e6, Bending::Sagging).unwrap();
    assert!(eq.bars.iter().all(|bar| bar.yielded && bar.strain <= -0.02));
    let fs = -eq.bars.iter().map(|bar| bar.force).sum::<f64>();
    // Relative errors 0.00068239, 0.0115272 and 0.00071390, respectively.
    for (name, value, reference, limit) in [
        ("F_s [kN]", fs / 1000.0, force, 0.00086),
        ("z [mm]", 1000.0 * eq.moment / fs, lever, 0.0145),
        ("M [kN·m]", eq.moment / 1000.0, moment, 0.00090),
    ] {
        let error = (value / reference - 1.0).abs();
        println!("{name}: {value} vs {reference}, relative error {error}");
        assert!(
            error < limit,
            "{name}: {value} vs {reference}, error {error} exceeds {limit}"
        );
    }
}
