# Mechanical validation under standard fire

## Simply supported beams

**PYRO-28 passes the revised coherence check on both meshes.** The Ø12
layouts are the acceptance cases. The original Ø16 layouts remain numerical
regressions. The equal-area layouts isolate the effect of bar distribution.
Each demand is 70% of that layout's cold design resistance.

| Target | Acceptance row | Demand (kN·m) | Refined failure (min) | Margin (min) |
| --- | ---: | ---: | ---: | ---: |
| R60 | 5Ø12 | 78.224 | 62.306 | +2.306 |
| R90 | 7Ø12 | 106.857 | 102.740 | +12.740 |
| R120 | 9Ø12 | 132.550 | 171.976 | +51.976 |

These layouts were selected after the original R60 and R90 shortfalls
were observed. The result applies only to the configurations tested.

### Original Ø16 regression cases

[EN 1992-1-2:2004, Table 5.5](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=53),
column 5, supplies the width and axis distance pairs. Each width exceeds
the corresponding column 4 width, so §5.6.1(8) allows the same axis distance
to the side and soffit. The selected height and reinforcement are test
assumptions. The tabulated method and Annex B.1 are separate procedures.
The rating is a minimum duration for this coherence check, not a measured
failure time.

All three beams are 500 mm deep with one evenly spaced bottom row of
hot-rolled B500 bars, siliceous C30/37 concrete, ISO 834 on both sides and
the soffit, and an ambient top. The initial temperature is 20 °C. The EC2
thermal model uses 1.5% moisture, 2300 kg/m³ and lower-limit conductivity.

For the cold reference, use the rectangular block of
[EN 1992-1-1:2004](https://www.romatrestrutture.eu/wp-content/uploads/2018/02/EN1992-1-1_2004.pdf)
§3.1.7 and the persistent design factors of Table 2.1N. In mm and MPa,
f_cd = 30/1.50, f_yd = 500/1.15, d = 500 − a, F = nπ8² f_yd,
x = F/(0.8 b f_cd) and M_Rd = F(d − 0.4x)/10⁶ kN·m. The test verifies
yield from strain compatibility. The resulting x is 54.636 mm in all
three cases. Assume full utilization at ambient ULS and apply η_fi = 0.7
to that action (§2.4.2 of the fire part). The fire solver itself uses
unit material factors, including at minute zero.

| Rating | b / a (mm) | Bottom bars | Cold M_Rd (kN·m) | Fire demand (kN·m) |
| --- | ---: | ---: | ---: | ---: |
| R60 | 300 / 25 | 3Ø16 | 118.840 | 83.188 |
| R90 | 400 / 35 | 4Ø16 | 154.956 | 108.469 |
| R120 | 500 / 50 | 5Ø16 | 187.139 | 130.997 |

### Results and mesh sensitivity

**The original Ø16 rows fall short at R60 and R90.** R120 passes.
The 500 °C method uses linear interpolation at the first undershoot between
minute samples. Each simulation covers 180 minutes. Refinement halves the
cell size and quarters the backward Euler time step.

| Target | Failure, 10 mm / 30 s (min) | Failure, 5 mm / 7.5 s (min) | Refined margin (min) | Refined M_Rd,fi at R (kN·m) |
| --- | ---: | ---: | ---: | ---: |
| R60 | 50.247 | 51.007 | −8.993 | 67.661 |
| R90 | 87.644 | 88.441 | −1.559 | 106.294 |
| R120 | 155.683 | 155.554 | +35.554 | 168.857 |

At 5 mm with the original 30 s step, failure occurs at 51.039, 88.464
and 155.558 min. Reducing the time step at that mesh size changes the
result by less than 0.04 min. Two mesh sizes alone cannot establish
convergence. The zone method at 5 mm / 30 s gives 50.965, 88.285 and
154.995 min. Both methods share the thermal field and steel laws.

At the target minute, the refined R60 and R90 corner bars reach about
679–681 °C (strength factors 0.276–0.281). Interior bars reach 451–454 °C
(0.882–0.887). Two of three bars are corner bars for R60 and two of four
for R90. For R120, three of five bars retain at least 99% of their strength.
All tension strains exceed 2% in magnitude. The hot corner bars explain the
loss of tensile force. These checks do not establish that either method
reproduces all the assumptions underlying the tabulated rules.

The regression checks compare against refined results with limits of 0.95,
1.00 and 0.162 min (about 1.25 times the observed mesh/time differences).

```sh
cargo test -p calcina-core --test table_5_5 -- --nocapture
cargo test -p calcina-core --test table_5_5 -- --ignored --nocapture
```

### Sensitivity to bar distribution

For each geometry, the same nodal temperatures feed two additional layouts.
The mechanical
model ignores the bars in the heat equation. The axis distances, material
properties and loading rule stay fixed. For diameter φ in mm the cold
calculation uses F = nπ(φ/2)² f_yd.

1. Select the nearest integer to n₀(16/12)² for Ø12 bars, where n₀ is the
   original bar count. Recompute the demand from each layout's cold capacity.
2. Double the bar count and divide 16 mm by √2. This theoretical diameter
   (11.314 mm rounded) preserves steel area, cold resistance and fire demand
   exactly. It isolates the effect of redistributing steel along the row.

The project validator checks spacing for all layouts. The two outer bars
stay at the same locations while their share of the total steel area falls
from 2/n₀ to 1/n₀ in the equal-area control. Both meshes must show longer
failure times than the original and meet each target in both additional
layouts.

| Target | Bottom row | Area change | Demand (kN·m) | Failure, 10 mm (min) | Failure, 5 mm (min) | Refined gain over original (min) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| R60 | 5Ø12 | −6.25% | 78.224 | 61.492 | 62.306 | +11.299 |
| R60 | 6 equal-area bars | 0% | 83.188 | 63.985 | 64.826 | +13.819 |
| R90 | 7Ø12 | −1.56% | 106.857 | 101.966 | 102.740 | +14.299 |
| R90 | 8 equal-area bars | 0% | 108.469 | 103.848 | 104.640 | +16.199 |
| R120 | 9Ø12 | +1.25% | 132.550 | 172.117 | 171.976 | +16.422 |
| R120 | 10 equal-area bars | 0% | 130.997 | 173.385 | 173.322 | +17.768 |

The time steps are 30 s and 7.5 s respectively. The regression test also
bounds each variant's difference from its refined result at approximately
1.25 times the measured difference. The equal-area diameter is a numerical
control, with no claim about availability or practical detailing.

For R60, the distinction between loads matters. At minute 60 the refined
5Ø12 capacity is 81.495 kN·m. This exceeds its own 78.224 kN·m demand but
falls short of the original 83.188 kN·m. The equal-area control reaches
90.843 kN·m under the original demand. Its gain is attributable to bar
distribution within this model, independent of the change in steel area.

## Published mid-span bending example

F. Robert, chapter 4 of [JRC90239, Structural Fire Design. Worked examples](https://publications.jrc.ec.europa.eu/repository/handle/JRC90239)
(2014). The [public report](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/2012_11_WS_fire.pdf#page=210)
gives materials in Table 4.2.1, reinforcement in Table 4.2.6 and the
120-minute calculation in Figure 4.4.5 and Tables 4.4.2–4.4.3, pp. 194–195.
The [CSV](jrc_midspan.csv) transcribes the mid-span data. Its two temperature
columns apply to one central and two corner bars, respectively.

This check starts from the published reduced width, effective depth and
steel temperatures. It isolates the steel factors and equilibrium calculation.
It does not simulate the thermal field, continuity, redistribution or support
sections of the original T beam. Only the tension row contributing to the
published mid-span steel force is modeled. Use hot-rolled curve 1 as indicated
by the published factors and verify yielding and at least 2% tensile strain.

| Quantity | JRC | Calcina | Relative error | Test limit |
| --- | ---: | ---: | ---: | ---: |
| Tension force (kN) | 134.7 | 134.792 | 0.0682% | 0.086% |
| Lever arm (mm) | 345 | 341.023 | 1.1527% | 1.45% |
| Moment (kN·m) | 46 | 45.967 | 0.0714% | 0.090% |

The published moment is rounded to whole kN·m. The lever arm differs by
3.98 mm. Calcina balances the 180 mm wide rectangular compression block at
25 MPa, giving z = d − F/(2 b f_cd,fi). The reference does not resolve that
difference. Each regression limit is about 1.25 times the observed error.

Run `cargo test -p calcina-core --test jrc_midspan -- --nocapture`.

### Bounded public search

Searches covered the [Designers' Guide](https://bookstore.emerald.com/designers-guide-to-en-1991-1-2-en-1992-1-2-en-1993-1-2-and-en-1994-1-2-hb.html),
[The Concrete Centre fire lectures](https://www.concretecentre.com/TCC/media/TCCMediaLibrary/PDF%20attachments/Lecture-8-Fire-jb.pdf#page=23),
[fib Bulletin 46](https://shop.fib-international.org/publications/fib-bulletins/434-fire-design-of-concrete-structures-structural-behavior-and-assessment-pdf)
and JRC worked examples. The book listings did not supply reproducible
numerical tables. The lecture illustrates the method and temperature charts.
The search stopped at the JRC example because its public tables give both
the input temperatures and independent mechanical results.
