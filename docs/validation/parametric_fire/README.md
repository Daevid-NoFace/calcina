# Parametric fire with cooling — sources and validation cases

PYRO-52, 2026-12-29. Clauses, equations and published cases for the
EN 1991-1-2 Annex A fire and for concrete sections that cool down.
The gas curve is implemented and tested in `crates/core/src/fire.rs`.
Section comparisons (PYRO-59) are in [Cooling benchmarks](#cooling-benchmarks).

## Gas curve — EN 1991-1-2:2002, Annex A

Read from the page images of the edition that incorporates the March 2009
corrigendum (PDF pp. 32–34, printed pp. 30–32). The copy stays local.
Time is in hours inside the equations.

| Item | Source | Rule |
| --- | --- | --- |
| Scope | A(1), A(2) | Compartments up to 500 m² of floor, no roof openings, height up to 4 m, mainly cellulosic fire load, complete burnout |
| Heating | (A.1) | `θg = 20 + 1325 (1 − 0.324 e^(−0.2 t*) − 0.204 e^(−1.7 t*) − 0.472 e^(−19 t*))` |
| Expanded time | (A.2a) | `t* = t Γ`, `Γ = (O/b)² / (0.04/1160)²` |
| Limits | A(3), A(7) | `0.02 ≤ O ≤ 0.20` m^½, `100 ≤ b ≤ 2200` J/(m²·s^½·K), `50 ≤ q_t,d ≤ 1000` MJ/m² |
| Peak time | (A.7) | `t_max = max(0.2·10⁻³ q_t,d / O, t_lim)` |
| Growth rate | A(10) | `t_lim` = 25 min (slow), 20 min (medium), 15 min (fast) |
| Fuel controlled | (A.2b), (A.8), (A.9) | If `t_max = t_lim`, heat with `Γ_lim`, using `O_lim = 0.1·10⁻³ q_t,d / t_lim` |
| Correction | (A.10) | If `O > 0.04`, `q_t,d < 75` and `b < 1160`, multiply `Γ_lim` by `k = 1 + ((O − 0.04)/0.04) ((q_t,d − 75)/75) ((1160 − b)/1160)` |
| Cooling | (A.11a–c) | `θg = θmax − r (t* − t*_max x)`, with `r = 625` for `t*_max ≤ 0.5`, `250 (3 − t*_max)` for `0.5 < t*_max < 2`, and `250` for `t*_max ≥ 2` |
| Cooling time | (A.12) | `t*_max = (0.2·10⁻³ q_t,d / O) Γ`. `x = 1` if `t_max > t_lim`, otherwise `x = t_lim Γ / t*_max` |
| Convection | §3.3.1.1(3) | `α_c = 35` W/(m²·K) on exposed faces |

`q_t,d` refers to the total enclosure area: `q_t,d = q_f,d A_f / A_t`.

Five details matter for the code:

- Cooling uses `Γ` even in the fuel-controlled case. `Γ_lim` applies only
  to heating. The two branches still meet at `t = t_lim`.
- The curve jumps when the regime changes. With `O = 0.04`, `b = 1160` and
  a fast fire, `θmax` is 487 °C at `q_t,d = 50` and 755 °C just above it,
  because (A.9) uses `0.1` where (A.7) uses `0.2`. This belongs to the
  standard. Do not smooth it.
- The gas stays at 20 °C once the cooling line reaches that value. The
  standard gives no lower bound. Example SX042a below draws the same floor.
- (A.10) can give `k ≤ 0` inside the permitted ranges. With `O = 0.20`,
  `b = 100` and `q_t,d = 50`, `k = −0.218`. This needs roughly `O ≥ 0.17`,
  `b ≤ 290` and `q_t,d ≤ 54`. Annex A then gives no heating curve, so
  Calcina rejects the input. Just above `k = 0` the curve is valid but very
  mild: 113 °C at the peak for `O = 0.20`, `b = 300`, `q_t,d = 50` and a
  medium fire.
- At exactly `t_max = t_lim` the fire is fuel controlled. Round-off can push
  `0.2·10⁻³ q_t,d / O` just above `t_lim`, so the comparison has a relative
  tolerance of 10⁻⁹.

Corrigendum EN 1991-1-2:2002/AC:2013 (February 2013, checked in French)
changes one thing in Annex A: the NOTE to A(7) now says that the fire is
ventilation controlled if `t_max`, not `t_lim`, is given by
`0.2·10⁻³ q_t,d / O`. Calcina already works that way. No equation changes.

### Checks for the curve

An independent script reproduced the equations above.

| Source | Input | Published | Script |
| --- | --- | --- | --- |
| [Access Steel SX042a](https://dan.ct.upt.ro/fire/files/ParametricFireCalc.pdf), pp. 3–4 | `O = 0.1024`, `b = 1234`, `q_t,d = 181.8`, medium | `Γ = 5.791`, `t_max = 0.355` h, `t*_max = 2.056`, `θmax = 1052` °C, cooling `1566 − 250 t*` | 5.791, 0.3551, 2.0563, 1052.26 |
| [Dimia et al.](https://orbi.uliege.be/bitstream/2268/95993/1/Possibility%20of%20collapse%20for%20concrete%20columns%20during%20and%20after%20the%20cooling%20phase.pdf), p. 10 | `Γ = 1`, 15 min of heating | 20 °C after 86 min | 85.5 min |
| Dimia et al., p. 11 | `Γ = 1`, 180 min of heating | 20 °C after 441 min | 441.06 min |

All three are ventilation controlled. No published fuel-controlled example
was found. For these cases (medium fire) the heating factors were checked by
hand, and the temperatures come from the script alone:

| Input | Heating factor | Peak at 20 min | Later |
| --- | --- | --- | --- |
| `O = 0.10`, `b = 1160`, `q_t,d = 100` | `Γ_lim = 0.5625` | 717.2 °C | 261.5 °C at 30 min |
| `O = 0.10`, `b = 500`, `q_t,d = 60` | `k Γ_lim = 0.9039` | 776.8 °C | 20 °C at 30 min |

## Cooling in EN 1992-1-2:2004

| Topic | Clause | Consequence |
| --- | --- | --- |
| Duration | §2.1.3(1)P | Load bearing is required through the decay phase, or for a specified period |
| Concrete strength | §3.2.2.1(7) | No strength gain on cooling. Use the maximum temperature reached |
| Reinforcing steel | §3.2.3(5) | Table 3.2 values may be used on the descending branch |
| Methods | §4.2.1, Note 1 | Annex B.1 covers standard and parametric fires. Annex B.2 is valid for standard fires only |
| 500 °C isotherm | §B.1.1(2), Table B.1(b) | `O ≥ 0.14` m^½. Minimum width 100, 140, 160, 200 and 240 mm for 200, 300, 400, 600 and 800 MJ/m² |

Table B.1(b) does not say whether its fire load density refers to the
floor (`q_f,d`) or to the enclosure (`q_t,d`). It cites Annex A of
EN 1991-1-2, whose curve uses `q_t,d`. Calcina compares `q_t,d` and must
state that reading in the report. `q_f,d` is larger for the same
compartment, so the floor reading would require a wider section.

## Material behaviour on cooling

EN 1992-1-2 gives no cooling rule for thermal properties. Calcina keeps
conductivity and density at their values for the maximum temperature
and spends the moisture peak once. Published models support these choices.

- Dimia et al., p. 7: evaporation energy is not recovered, density keeps
  its value at maximum temperature, and conductivity does not recover.
- [ACI Foundation CRC 2020 P0039](https://www.acifoundation.org/Portals/12/xBlog/uploads/2022/7/21/CRC_2020_P0039_BehaviorandDesignConcreteStructures.pdf),
  pp. 11–12 and 22: measured diffusivity is mostly irreversible, and may be
  held at its value for the maximum temperature.

| Material | Temperature used | Basis |
| --- | --- | --- |
| Concrete | Maximum | §3.2.2.1(7) |
| Hot-rolled steel | Current | §3.2.3(5). Dimia et al., p. 7, also recover strength and stiffness |
| Cold-worked steel | Maximum | Calcina assumption, more severe than §3.2.3(5) |
| GFRP | Maximum | Calcina assumption. The [reduction fits](../frp/README.md#gfrp-material-factors--pyro-36) are hot values, not residual ones |

### Strength on cooling

`crates/core/src/mechanics/history.rs` holds the rule in the table and
computes the maximum. It acts only under a parametric fire.

- The maximum is taken node by node over the minute frames, then interpolated.
  Against the 30 s solver steps it was at most 0.6 °C lower at 20–60 mm depth
  and 2.3 °C at the surface. At 10 mm it was at most 1.3 °C lower, except for
  10.6 °C at the extreme inputs `O = 0.20`, `b = 100`. This covers six fires
  on a 300 × 300 mm section with 10 mm cells, three of them peaking between
  two minutes. Fuel-controlled fires always peak on a whole minute.
- GFRP strength interpolates the nodal maxima, which is never below the
  maximum of the bar itself. The T_g screen uses the bar's own history.
- The ACI shear check deducts the concrete displaced by a compressed steel bar.
  Whether that concrete remains depends on the maximum, even when the bar
  itself uses its current temperature.
- Resistance can rise in small steps without any recovery of strength. The 0.9
  factor of EN 1992-1-1 §3.1.7(3) stops applying when the compression zone no
  longer narrows. With 25 mm cells this raised the SX042a beam by 0.36 % at
  minute 7. With 12.5 mm cells it did not occur.

**Not modelled.** Concrete can lose further strength while it cools.
Dimia et al., p. 8, apply an additional 10 % from EN 1994-1-2. The 500 °C
isotherm method keeps full strength below 500 °C, so it cannot represent
this loss. State the limitation next to every verdict that includes cooling.

## Full-fire verdict

For each active bending or shear action, Calcina stops at the first sample
below demand and interpolates the crossing from the preceding minute.
Later recovery cannot undo a failure. A crossing at or before the analytical
gas peak gives `failed_heating`, a later one gives `failed_cooling`.
An unresolved sample before failure keeps the result indeterminate.

With no undershoot or gap, `survived` requires all three conditions at the
last sample: the peak has passed, the gas has returned to 20 °C and every
current nodal temperature is strictly below 25 °C. Otherwise the result is
`fire_not_completed`, even at 480 min. The 5 °C tolerance is a Calcina
approximation to thermal equilibrium. It is not a Eurocode criterion.
The additional concrete strength loss on cooling described above is omitted.

For Table B.1(b), take the first row covering q_t,d, including the 200 row
for lower loads. For example, 350 MJ/m² requires 160 mm. Above 800 MJ/m²
there is no tabulated minimum. A missing minimum, insufficient original
width or O below 0.14 m^½ sets `parametric_limits.numerical_only` on the
series. Keep the numerical result with a warning. Parametric fires receive
no R class or `numerical_threshold_min`.

The regression in `crates/core/tests/parametric_mechanics.rs` uses a
100 × 120 mm beam with two Ø12 bars at 25 mm axis distance, a 10 mm mesh
and a medium fire (O = 0.15 m^½, b = 1500 J/(m²·s^½·K), q_t,d = 100 MJ/m²).
The gas peaks at 20 min. A demand of 8.0 kN·m fails during heating and
7.6 kN·m during cooling despite later recovery to 8.61 kN·m. At 1 kN·m
and 1 kN both checks are incomplete at 180 min (hottest node 31.01 °C)
and pass at 240 min (23.40 °C).

## Cooling benchmarks

Both references are SAFIR simulations. They provide a numerical comparison
without experimental verification. The tests exercise only heat transfer.
The column geometry does not extend the scope of the mechanical methods.

Run the two column comparisons, the location scan, the refinement study and the
exploratory slab calculations together with

```sh
cargo test -p calcina-core --test parametric_cooling -- --include-ignored --nocapture --test-threads=1
```

### Dimia et al., Figures 5 and 6

**Open discrepancy.** In the 180 min fire, node 121 at the heated corner
is much hotter in Calcina. At 120 min the paper gives about 546 °C and
Calcina gives 754.20 °C using the paper's concrete inputs. The computed
peak is 903 °C at 205 min, compared with about 732 °C near 230 min in
Figure 6. The test tracks this difference as a regression. The long-fire
corner history remains unvalidated.

[Dimia et al.](https://orbi.uliege.be/bitstream/2268/95993/1/Possibility%20of%20collapse%20for%20concrete%20columns%20during%20and%20after%20the%20cooling%20phase.pdf)
describe the column on pp. 4–7 and the bar locations on pp. 10–12.
[dimia.csv](dimia.csv) contains 105 readings from the five plotted paths
in Figures 5 and 6. The paths were read from the vector PDF in legend
order. For each vertical slice at 0.06 PDF point spacing, take the midpoint
of the stroke edges, approximating each cubic segment by eight chords.
Interpolate between visible fragments across dashed gaps and round to
whole °C. These readings are approximate, especially on steep slopes and
across gaps (up to about 18 min). For reproduction, the plot origins in PDF
points from the upper left and the spans used for scaling are

| Figure | Origin (x, y) | Horizontal span | Vertical span upwards |
| --- | --- | --- | --- |
| 5 | 127.44, 497.40 | 374.88 pt / 1000 min | 284.16 pt / 350 °C |
| 6 | 128.88, 371.52 | 377.16 pt / 1500 min | 275.88 pt / 800 °C |

The full section is 300 × 300 mm with three heated faces and an adiabatic
top. Model the left half, insulated at x = 150 mm. The 30 mm cover and
16 mm diameter put bar centres at 38 mm. Relative to the lower left
corner, nodes 121, 26, 231, 390 and 333 are at (38,38), (150,38),
(38,150), (38,262) and (150,262) mm. Calcina samples concrete at those
locations. SAFIR includes the bars in its thermal mesh. The [independent calculation](#corner-investigation) below estimates the effect of steel.

Use Γ = 1, O = 0.04 m^½, b = 1160 J/(m²·s^½·K), fast growth, h = 35 W/(m²·K)
and ε = 0.7. For 15 min use q_t,d = 50.0001 MJ/m² to stay on the
ventilation-controlled side of the regime change (15.00003 min). For
180 min use 600 MJ/m². The gas returns to 20 °C at 85.51 and 441.06 min.
The core test follows the second case to 600 min to sample late cooling.
The 480 min limit on CLI and WASM projects is unchanged.

Both runs use 10 mm cells and 30 s steps. The test material uses the
[EC2 §3.3.3 upper limit](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=30),
2400 kg/m³ and 46 kg/m³ water (1.917% by mass). Defaults use the lower
limit, 2300 kg/m³ and 1.5%. Both retain Calcina's irreversible properties
and specific-heat treatment. Differences between runs include all three
input changes.

| Heating | Concrete | Samples | Mean absolute error [°C] | Max absolute error [°C] | Max after gas returns to 20 °C [°C] |
| --- | --- | ---: | ---: | ---: | ---: |
| 15 min | Paper inputs | 45 | 6.81 | 37.54 | 15.56 |
| 15 min | Defaults | 45 | 3.81 | 11.78 | 10.64 |
| 180 min | Paper inputs | 60 | 35.49 | 208.20 | 119.65 |
| 180 min | Defaults | 60 | 35.87 | 196.00 | 125.51 |

For the short fire, node 333 peaks at 109 °C after 174 min with the
paper inputs and 98 °C after 192 min with defaults. Figure 5 shows
about 104 °C near 192 min. Both runs capture heating after the gas
returns to ambient. For the long fire the other four bars have maximum
errors of 20.01–43.70 °C with the paper inputs. Each bar has its own
regression bound of approximately 1.25 times its measured maximum.
Those bounds are specific to these readings and carry no design tolerance.

Halving the mesh size to 5 mm and reducing the step to 7.5 s changed
the five minute histories by at most 5.86 °C in either fire. The long-fire
corner error at 120 min increased to 208.35 °C. Repeating the 10 mm run
on the full section changed the sampled histories by at most 0.83 °C and
gave 754.23 °C at that corner. Neither check explains the discrepancy.

### Corner investigation

**Keep the digitised values and the published coordinates.** The 208 °C
difference occurs during heating, 60 min before the long fire starts to
cool. Changing the cooling rule cannot explain it. The original SAFIR
mesh, node map and time histories would be needed to establish the cause.

**Figure check.** The paper states that Figures 5 and 6 use the same
locations. The gas histories agree up to minute 15, after which the long
fire stays hotter. Yet the solid line labelled 121 is substantially cooler
in Figure 6 for part of the next half hour. The extra readings below are
diagnostic and outside the 105-point error statistics.

| Minute | Figure 5, short fire [°C] | Figure 6, long fire [°C] |
| ---: | ---: | ---: |
| 30 | 260 | 191 |
| 35 | 295 | 222 |
| 45 | 331 | 277 |
| 60 | 333 | 348 |

A separate raster check at 16 pixels per PDF point confirms the inversion.
At minute 35 the top dark stroke spans approximately 284–306 °C in Figure 5
and 205–241 °C in Figure 6. At minute 120 in Figure 6 it spans 539–555 °C,
consistent with the vector reading of 546 °C. These spans include line
thickness and slope. The occasional merging of strokes makes them unsuitable
as measurement uncertainties.

**Independent discretisation.** [corner_fv.rs](corner_fv.rs) solves only
the first 120 min of heating. It uses vertex-centred finite volumes, harmonic
face conductivity, explicit Euler stepping and apparent heat capacity.
It shares the physical assumptions of the homogeneous comparison and
implements the gas curve, thermal properties and boundary fluxes separately
from Calcina. Temperatures are interpolated bilinearly at the five bar centres.
Run from the repository root with

```sh
rustc --edition 2024 -O docs/validation/parametric_fire/corner_fv.rs -o /tmp/calcina-corner
/tmp/calcina-corner
```

| Heating time [min] | Figure 6 [°C] | Calcina 10 mm [°C] | Finite volumes 2 mm [°C] | With Ø16 steel [°C] |
| ---: | ---: | ---: | ---: | ---: |
| 30 | 191 | 320.11 | 317.92 | 312.44 |
| 45 | 277 | 443.73 | 442.33 | 435.22 |
| 60 | 348 | 534.28 | 533.33 | 525.29 |
| 120 | 546 | 754.20 | 754.33 | 734.08 |

The homogeneous calculation uses 0.75 s steps at 2 mm. At 3 mm and 1.5 s
it gives 754.53 °C at minute 120. The integration test checks the four
homogeneous 2 mm values independently of the paper's regression bounds.

For a sensitivity check, assign steel to control volumes centred strictly
inside each Ø16 circle, with perfect contact and temperature-dependent
properties from [EN 1994-1-2:2005, equations 3.2 and 3.3](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1994.1.2.2005.pdf#page=38).
At 2 mm the corner disk occupies 180 mm² versus a nominal 201 mm².
The stair-stepped interface limits accuracy. Steel requires smaller time
steps because of its higher diffusivity. At 3 mm / 0.10 s and 2 mm / 0.05 s
the corner reaches 733.09 and 734.08 °C respectively. This estimate leaves
about 188 °C unexplained. Removing the side exposure entirely gives
495.36 °C without steel, but also lowers node 231 to 80.27 °C versus
502 °C in Figure 6. It is inconsistent with the other readings.

**Location sensitivity.** The ignored `dimia_location_scan` test ranks every
node of the 5 mm half mesh by root mean square error against the solid line,
using 30 s steps, homogeneous concrete and all CSV times for each fire.

| Point (x, y) [mm] | Short-fire RMSE [°C] | Long-fire RMSE [°C] |
| --- | ---: | ---: |
| (45, 40), best short-fire match | 6.93 | 109.88 |
| (40, 105), best long-fire match | 60.24 | 3.76 |

The best long-fire result within the actual corner disk still has
109.84 °C RMSE. The long-fire curve resembles a location closer to one
exposed face than to the other. A different sampling location or series
assignment is plausible. This search cannot identify a SAFIR node and
does not justify moving the bar or calibrating material properties.

### ACI slab sensitivity

[ACI Foundation CRC 2020 P0039](https://www.acifoundation.org/Portals/12/xBlog/uploads/2022/7/21/CRC_2020_P0039_BehaviorandDesignConcreteStructures.pdf),
§5.1.1 and Figures 58–59, pp. 59–61. The highest plotted points on
the unexposed face are approximately 220.5 °C at 115 min (90 mm slab)
and 213.2 °C at 144 min (105 mm). The 220 °C criterion is a limit,
distinct from a temperature read off Figure 58.

The report specifies siliceous concrete, fire below, ambient air above
and insulated sides. The slab-specific conductivity, moisture, density
and film coefficients could not all be confirmed. Assume Γ = 1, the
same O, b and growth as above, q_t,d = heating minutes / 0.3 in MJ/m²,
2300 kg/m³, h = 35 and 4 W/(m²·K), ε = 0.7 and 20 °C initially.
Integrate the top edge of a 10 mm strip at every 30 s step through
300 min, with 2.5 mm cells. Vary moisture and the EC2 conductivity limit.

| Slab / heating | Moisture | Lower limit peak [°C] / time [min] | Upper limit peak [°C] / time [min] |
| --- | ---: | ---: | ---: |
| 90 mm / 43 min | 1.5% | 197.4 / 123.5 | 232.4 / 111 |
| 90 mm / 43 min | 3% | 187.3 / 128 | 224.6 / 114 |
| 105 mm / 60 min | 1.5% | 194.8 / 161 | 229.9 / 145 |
| 105 mm / 60 min | 3% | 185.4 / 166.5 | 222.7 / 148 |

Changing conductivity shifts the peak by 35–37 °C at fixed moisture.
Both reference peaks lie within the explored range. These cases have no
acceptance tolerance and do not establish which inputs SAFIR used.
