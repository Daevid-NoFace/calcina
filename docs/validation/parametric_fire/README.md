# Parametric fire with cooling — sources and validation cases

PYRO-52, 2026-12-29. Clauses, equations and published cases for the
EN 1991-1-2 Annex A fire and for concrete sections that cool down.
The gas curve is implemented and tested in `crates/core/src/fire.rs`.
No Calcina section result appears here yet.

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

## Candidate temperature benchmarks

Both cases are computed, not measured. No furnace data with cooling
was found.

### Column of Dimia et al. (SAFIR)

- 300 × 300 mm, fire on three faces, fourth face adiabatic, 8 Ø16 with
  30 mm cover (pp. 4–6).
- `Γ = 1`, `h = 35` W/(m²·K), `ε = 0.7`, siliceous concrete, 2400 kg/m³,
  46 kg/m³ of water, **upper-limit** conductivity, properties irreversible
  on cooling (p. 7). Bars are part of the thermal model.
- Figures 5 and 6 plot five bars after 15 and 180 min of heating. In
  Figure 5 the corner bar peaks near 340 °C and the bar at the adiabatic
  face near 100 °C, long after the gas peak.

This is the main case for `PYRO-59`. The test needs the upper-limit
conductivity, which Calcina does not offer to users. Bar conduction is
absent from Calcina and will add a difference.

### Slabs of the ACI report (SAFIR)

- 90 mm siliceous slab, 43 min of heating with `Γ = 1`: Figure 58 (p. 61)
  plots the unexposed face. The criterion on p. 60 places its peak at the
  220 °C limit.
- 105 mm slab, 60 min of heating: Figure 59 (p. 61) peaks near 213 °C.
- The thermal inputs for these slabs still need confirmation in the report.
  Do not set a tolerance until they are known.
