# GFRP in fire — sources and validation cases

PYRO-35, 2026-12-21. This review covers internally reinforced concrete beams
and one-way slabs. The main distinction for validation is that **the 70 min
result for the 305 × 533 mm beam is a prediction**. The original paper gives
no measured time for that beam. The [beam comparisons](#beam-comparisons)
use independent furnace tests for temperatures.

## ACI CODE-440.11-22 — ambient section resistance

The maintainer supplied Chapter 22 in two unit systems. Use the **SI** half
(PDF pp. 33–64, March 2023 printing, errata through 2025-01-14, ISBN
978-1-64195-209-5). Printed pp. 155–168 correspond to PDF pp. 39–52.
The first half uses inch-pound coefficients. The public
[ACI preview](https://www.concrete.org/Portals/0/Files/PDF/Previews/440.11-22_preview.pdf)
provides the chapter index, introduction and scope. The extract stays local.

ACI's introduction limits use where a fire rating is required to approved
alternatives (§1.10.1). R1.1.1 excludes mixed reinforcement. Calcina combines
ambient nominal strength, the EC2 500 °C reduced section and temperature
models for teaching. Unit fire factor φ = 1, steel/GFRP combinations and
heating stirrups at point P are project assumptions. Keep them separate from
the `aci_440_11.*` clause references in reports.

### Verified in the SI extract

Use MPa, mm and N in the expressions below. Convert at the boundary with
the SI solver. A leading R identifies commentary.

| Check | Source | Consequence for the calculation |
| --- | --- | --- |
| Nominal vs design | §22.1.3 | Chapter 21 supplies design factors. Compare nominal quantities for the cold reference. |
| Equilibrium | §§22.2.1.1–2, 22.2.2.1–3, 22.3.1.1 | Linear strains, force equilibrium, concrete tension neglected, ultimate compression strain 0.003. Check each bar layer. |
| Concrete block | §§22.2.2.4.1–3, Table 22.2.2.4.3 | Stress `0.85 f'c` over depth `β₁ c`. For 21–28 MPa use 0.85. Above 28 the sloping branch is `0.85 − 0.05 (f'c − 28)/7`. The top branch gives 0.65 from 55 MPa. See boundary issue below. |
| Compression bars | §22.2.3.3 | Count the gross compressed concrete once. Add no separate GFRP force there. |
| GFRP rupture | R22.3.1.1, pp. 157–159 | Below 0.003 the crushing block parameters do not describe the actual concrete stress distribution. For a singly reinforced rectangle, (a)–(b) give a conservative check using `c_bal = d ε_cu/(ε_cu + ε_fu)` and `M = A_f f_fu (d − β₁ c_bal/2)`. Keep this check distinct from a strain-dependent solution for multiple layers. |
| One-way shear | §§22.5.1.1–3, 22.5.1.6, 22.5.3.1 | `V_n = V_c + V_f`. Check the separate web limit `V_u ≤ φ 0.2 f'c b_w d`. Limit the numerical value of `√f'c` in `V_c` to 8.3. |
| Concrete shear | §22.5.5.1, Table 22.5.5.1, R22.5.5.1 | With zero axial load, `V_c = max(0.42 k_cr, 0.066) λ_s √f'c b_w d`. Use the cracked elastic neutral axis ratio in [0, 1]. For one tensile layer in a rectangle, `x = A_f E_f/(b_w d E_c)` and `k_cr = √(2x + x²) − x`. Recompute for other shapes by compatibility and equilibrium. |
| Size effect | Table 22.5.5.1.3 | Below minimum shear reinforcement use `λ_s = min(1, √(2/(1 + 0.004 d)))` with `d` in mm. At or above the minimum use 1. |
| Vertical GFRP legs | §§22.5.3.3, 22.5.8.1–2, 22.5.8.5.1, .3, .5 | `V_f = A_fv f_ft d/s` counts all effective legs per spacing. The stress limit depends on §20.2.2.6. |

**Supported range.** The printed SI table includes 55 MPa in both (b)
and (c), giving 0.657142857 and 0.65 respectively. Calcina limits GFRP
flexure to 21–50 MPa, the intersection of the SI table and the project
range. Revisit the overlap before extending the project above 50 MPa.

### Additional provisions checked for shear

PYRO-41 uses the public [ACI CODE-440.11-22 inch-pound text and SI
appendix](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=243)
for the provisions referenced by the supplied SI chapter. For conversion,
1 psi = 0.006894757 MPa. A coefficient multiplying the square root of
strength scales by √0.006894757. The code uses the published SI coefficients.

| Source | SI value or input rule |
| --- | --- |
| [§9.6.3.4(a,b)](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=92) | With negligible torsion, compare `A_fv f_ft / (b_w s)` to `max(0.062 √f′c, 0.35)` MPa. The US values 0.75 and 50 convert to about 0.0623 and 0.3447. The SI appendix labels these rows 9.6.3.3(a,b). The body and R22.5.5.1.3 identify §9.6.3.4. |
| [§19.2.2.1(b), SI appendix](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=244) | Normalweight concrete uses `E_c = 4700 √f′c` MPa. Converting the inch-pound coefficient 57000 gives about 4733. |
| [§§20.2.2.1–7](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=150) | Use the nominal area and elastic tensile modulus. The straight and bent portions have separate design strengths after environmental reduction. The bend strength cannot exceed the straight value. The transverse stress limit is `min(f_fb, 0.005 E_f)`. |
| [§25.3.2 and Table 25.3.1](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=195), [§25.7.1](https://plastpolimerperu.com/wp-content/uploads/2023/12/ACI_440_11_22_Building_code_requirements_for_structural_concrete.pdf#page=200) | Bend dimensions, enclosed bars, leg extent and end anchorage require detailing information. Calcina assumes effective vertical legs and does not check these requirements or infer strength from bend radius. |

### Remaining source and scope checks

| Missing text | Dependency |
| --- | --- |
| §20.2.1 and ASTM D7957 | Product qualification and test data remain the caller's responsibility. |
| §§4.11, 20.5 and corresponding commentary, §25.4 | Check fire restrictions, protection, cover and development separately. No development-length verification follows from the temperature check below. |

## GFRP material factors — PYRO-36

Temperatures are in °C. Factors multiply the 20 °C tensile strength and
elastic modulus. These are hot properties. The fits do not establish residual
strength after cooling.

### Bisby (default)

[Firmo (2015), Eq. 2.5 and Table 2.2](https://coregroup.tecnico.ulisboa.pt/uploads/Theses/PhD_Joao_Firmo.pdf#page=51)
and [Wafa (2022), Eq. 2-21 and Table 2-2](https://escholarship.org/content/qt9kc2j8nm/qt9kc2j8nm_noSplash_73ed4ac0c8a5a1afeaed09b652e36f20.pdf#page=51)
agree on the GFRP coefficients. Wafa [13] cites Bisby's Queen's thesis
(2003). The [Edinburgh catalogue](https://www.research.ed.ac.uk/en/publications/fire-behaviour-of-fibre-reinforced-polymer-frp-reinforced-or-conf/)
dates the Canadian library publication to 2005. These two reproductions
are the numerical sources. The original coefficient table was unavailable.

For either property, the published fit is
`r(T) = (1 + a)/2 − (1 − a)/2 · tanh(b (T − c))`.
The table below includes the source's 10⁻³ multiplier in `b`.

| Property | a [–] | b [1/°C] | c [°C] | Calculated r(20) | r(c) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Tensile strength | 0.10 | 0.00810 | 289.14 | 0.988645318 | 0.550 |
| Elastic modulus | 0.05 | 0.00791 | 320.35 | 0.991863796 | 0.525 |

**Calcina convention.** Divide each raw fit by its own `r(20)` for the
fire calculation. This preserves the input properties at 20 °C. Check the
raw fits independently. Their hot asymptotes are `a`, so the normalized
limits are `a/r(20)`. The residual tails are empirical extrapolations.

### Saafi and the SCBEAM convention

[Saafi (2002), Composite Structures 58, pp. 11–20](https://doi.org/10.1016/S0263-8223(02)00045-4),
p. 14, Eqs. 4–5 and adjacent GFRP branches, cross-checked against the
[EXCO 2022 poster](https://exco.webs.upv.es/exco22/46-PosterEXCO22.pdf).
The local 2021 CUJAE thesis by David Martínez González, printed p. 9
(PDF p. 28), Tables 4–5, sets a different cold endpoint.

| T [°C] | Published k_f | Calcina k_f (Table 4) | k_E (both, Table 5) |
| --- | --- | --- | --- |
| 0–20 | 1 − 0.0025 T | 1 | 1 |
| (20, 100] | 1 − 0.0025 T | same as published | 1 |
| (100, 300] | 1 − 0.0025 T | same as published | 1.25 − 0.0025 T |
| (300, 400] | 1 − 0.0025 T | same as published | 2 − 0.005 T |
| >400 | 0 | 0 | 0 |

At 20 °C the paper gives 0.95 and the thesis gives 1. Keep the jump
immediately above 20 °C. At 300 °C the factors are 0.25 and 0.5. At
400 °C both vanish. A zero-stiffness bar contributes no force. Avoid
computing a rupture strain as 0/0.

### Numerical cross-check

Compared the Rust factors every 0.1 °C from 0 to 1260 °C (12,601 samples).
The independent calculation used decimal arithmetic for the equivalent
Bisby expression `a + (1 − a)/(1 + exp(2b(T − c)))`, with normalization
at 20 °C. For Saafi it used straight lines through the branch endpoints
and the thesis cold override. Maximum absolute differences were 2.22 × 10⁻¹⁶
for both Bisby factors, 1.11 × 10⁻¹⁶ for Saafi strength and 1.67 × 10⁻¹⁶
for Saafi modulus. Material variability lies outside this arithmetic check.

## ASTM E119 — PYRO-37

Use [E119-14](https://store.astm.org/e0119-14.html) as a reproducible
reference edition. The thesis gives no edition. §7.1.1.1 and Fig. 1 define
the exposure. [Informative Table X1.1, pp. 15–16](https://www.portlandoregon.gov/bds/appeals/index.cfm?action=getfile&appeal_id=11596&file_id=9316#page=15)
provides the intermediate points. The 61 Celsius entries agree with
[E119-05a, Table X1.1](https://rainbowatticstair.com/wp-content/uploads/Fire_Rating_Documents_1.pdf#page=16).
Use the printed Celsius values directly. Rounding the Fahrenheit entries
again can shift a point by 1 °C.

| Start–end [min] | Step [min] | Furnace temperature [°C], in time order |
| --- | ---: | --- |
| 0–60 | 5 | 20, 538, 704, 760, 795, 821, 843, 862, 878, 892, 905, 916, 927 |
| 65–120 | 5 | 937, 946, 955, 963, 971, 978, 985, 991, 996, 1001, 1006, 1010 |
| 130–240 | 10 | 1017, 1024, 1031, 1038, 1045, 1052, 1059, 1066, 1072, 1079, 1086, 1093 |
| 250–360 | 10 | 1100, 1107, 1114, 1121, 1128, 1135, 1142, 1149, 1156, 1163, 1170, 1177 |
| 370–480 | 10 | 1184, 1191, 1198, 1204, 1211, 1218, 1225, 1232, 1239, 1246, 1253, 1260 |

Calcina interpolates linearly between samples. At 70 min the gas is at
946 °C. The sample interval changes at 120 min. §7.1.1.1 gives 1260 °C
from 8 h onward. The curve sets gas temperature only. Calcina keeps the
[ISO heat-transfer assumptions](../../thermal-solver.md). In Rust use
`section.boundaries_for(project.fire.gas())`. Files v1 and v2 remain ISO-only.

**Regression check.** The Annex A half-beam (150 × 600 mm, right edge
adiabatic, 5 mm cells, 30 s time step) produced identical ISO 834 output
before and after adding E119. Compared all 3751 nodal temperatures at
each of 240 steps and their final maxima as little-endian f64 values
(7,231,928 bytes), plus the CLI CSV at one-minute intervals (15,138,651
bytes). With E119 on the same mesh the hottest node at 120 min reached
1009.13 °C versus 1048.14 °C under ISO 834. This checks curve selection.
Experimental validation of E119 heating remains open.

## Section equilibrium — PYRO-39

`mechanics::solve_with_laws` takes fixed effective properties for each bar,
an ultimate concrete strain and a function returning the equivalent block
stress and depth factor at the current concrete strain. Compression is
positive. For neutral axis depth `c > 0` and bar depths `d_i` measured from
the retained compression face, the limiting curvature is

```text
κ = min(ε_cu / c, min_i [(f_fu,i / E_i) / (d_i − c)])
ε_c = κ c
ε_i = κ (c − d_i)
```

Only active tensile GFRP bars (`d_i > c`, positive strength and modulus)
enter the inner minimum. Compressed GFRP contributes no force. Steel can
yield in either direction. The search first checks the largest positive
balanced depth `d_i ε_cu / (ε_cu + f_fu,i / E_i)` for simultaneous failure.
Below that depth the controlling bar can change during bisection. At the
zero-depth endpoint, GFRP may still limit curvature and keep steel elastic
even outside the retained face. The engine stops at first rupture.

### Hand checks

These tests use a 300 mm wide rectangle and a **test-only parabola** with
`σ = 30 (2u − u²)` MPa and `u = ε / 0.003`. At the extreme fibre let
`r = ε_c / 0.003`. Integration over depth gives mean stress
`30 (r − r²/3)` MPa and a resultant at
`c (r/3 − r²/12) / (r − r²/3)`. The test block matches both quantities.
The equivalence assumes constant width. PYRO-40 owns the production
concrete law and the separate ACI commentary comparison.

GFRP modulus is 50 GPa and steel modulus is 200 GPa. Each layer below
lists material, depth [mm], area [mm²] and effective strength [MPa].

| Case | Layers | c [mm] | ε_c [–] | Concrete force [kN] | Moment [kN·m] |
| --- | --- | ---: | ---: | ---: | ---: |
| Crushing | GFRP 450/3000/600 and 40/500/600 | 150 | 0.003 | 900 | 354.375 |
| Rupture, both directions | GFRP 450/312.5/600 | 50 | 0.0015 | 187.5 | ±81.09375 |
| Balanced | Two GFRP bars, each 450/450/600 | 90 | 0.003 | 540 | 224.775 |
| Hybrid, changing governing layer | GFRP 375/250/300 and 450/250/380, steel 150/375/434.783 | 75 | 0.0015 | 281.25 | 79.8046875 |
| Hybrid, reduced face | GFRP 360/812.5/600, steel −5/1000/500 | 40 | 0.0015 | 150 | 175.0875 |

In the first hybrid case the deeper GFRP has the larger balanced depth
(127.36 vs 125 mm). At equilibrium the shallower bar reaches 300 MPa
while the deeper one reaches 375 MPa. The three tensile forces are
75, 93.75 and 112.5 kN. In the reduced section, compression steel supplies
337.5 kN in addition to the concrete force.

Maximum relative errors in depth and moment were each 7.451 × 10⁻¹⁰
(limit 9.4 × 10⁻¹⁰). Maximum normalized force residual was 7.078 × 10⁻¹⁰
(limit 10⁻⁹). These are numerical checks of the equilibrium engine.

## Flexure on the reduced section

PYRO-40. In Rust, prepare `mechanics::aci_flexure::AciFlexure` with the
project and its thermal mesh. `point` evaluates one minute in both bending
directions. `series` takes consecutive nodal fields starting at minute zero,
selects the direction from the signed action and interpolates the first
undershoot. Unknown samples interrupt interpolation. Time thresholds are
numerical only. The EC2 Table B.1 class does not apply. `trace` returns the
equilibrium, governing limit, calculation steps and contours for one direction.

The method requires longitudinal GFRP. Each bar uses the concrete
temperature at its centre. Calcina treats `f_ck_mpa` as the numerical
value of f′c, takes `f_fu_mpa` as the supplied **design** strength at 20 °C
and applies only k_f to that strength and k_E to the input modulus.
The caller is responsible for any conversion from guaranteed strength.
Calcina does not check product qualification or apply another environmental factor.
See the [Chapter 22 checks](#verified-in-the-si-extract) above.

The section retains concrete at or below 500 °C. All bars keep their
original coordinates. GFRP in compression adds zero force to the gross
block. Steel in hybrid sections follows the M3 temperature curves and
strain checks. Calcina uses φ = 1 for the fire comparison. The EC2 10%
narrowing correction does not enter the ACI block. Empty concrete or
complete loss of tension reinforcement gives zero resistance. Other
unresolved equilibria remain unknown. One-way slabs use a 1 m strip
with adiabatic sides.

### Concrete block and rupture comparison

Crushing and balanced failure use the Whitney block at ε_cu = 0.003.
For earlier rupture, Calcina uses the shape of the
[EC2 parabola-rectangle diagram](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/EN1992_1_Walraven.pdf#page=50)
(EN 1992-1-1:2004 §3.1.7 and Table 3.1). The normalization below is a
Calcina assumption. The trace distinguishes the `aci_440_11.*` provisions
from `calcina.normalized_parabola_rectangle`, `calcina.gfrp_fire` and
the material fits.

Let `z` be depth divided by neutral axis depth, measured from the retained
compression face. At `r = ε_c / 0.002`, the dimensionless stress profile
is `s(z) = 1 − max(0, 1 − r(1 − z))²`. Over 0 ≤ z ≤ 1, set
`m = ∫s dz`, `β = 2∫zs dz / m` and `α = m/β`. At r = 1.5 these give
α_u = 49/51 and β_u = 17/21. The effective stress and depth are

```text
σ_block = 0.85 f′c · α/α_u
a       = β₁ c · β/β_u
```

Both factors meet Whitney continuously at crushing. The solver clips this
equivalent block against the actual retained polygons. The profile moments
assume constant width, so applying the same factors to irregular sections
is an approximation. Independent experimental validation is pending.

The equilibrium moment determines the resistance curve and failure time.
For rupture in an intact rectangle or slab with a single homogeneous GFRP
layer, the trace also reports the signed R22.3.1.1(a)–(b) comparison.
It is omitted for varying effective properties, multiple layers, mixed
reinforcement, T/I shapes and thermally cut sections.

### Numerical checks

Unless noted, the beam is 300 × 500 mm, d = 460 mm, f′c = 35 MPa,
β₁ = 0.80, 2Ø16 GFRP with f_fu = 800 MPa and E_f = 50 GPa.
The cold crushing reference solves the quadratic
`0.85 f′c b β₁ c² + A_f E_f ε_cu (c − d) = 0`. For rupture the independent
calculation integrated each polynomial branch by Simpson's rule, exact for
the quadratic stress and cubic first moment. It then balanced axial force
in mm and N before converting the resulting moment.

| Case | Reference moment [kN·m] | Relative error |
| --- | ---: | ---: |
| 4Ø20, 20 °C, both signs, Whitney | ±293.862972 | 1.308e-9 |
| 2Ø16, 20 °C, rupture | 141.755850 | 6.23e-11 |
| Top 50 mm removed, bars at 20 °C | 125.816032 | 1.13e-10 |
| Mirrored beam, Saafi at 300 °C | −36.116456 | 2.17e-11 |
| 200 mm slab, d = 160 mm, 1 m width | 49.531454 | 7.74e-11 |
| [Hybrid example](../../examples/hybrid-astm.json), 20 °C | 216.897580 | 7.47e-10 |

The cold rupture comparison using R22.3.1.1 gives 138.635375 kN·m.
The regression limit for equilibrium moments is 1.64e-9, about 1.25
times the peak measured error and within the 1e-6 milestone tolerance.

The ASTM E119 integration test adds a **150 kN·m sagging action** to the
hybrid example and uses a 12 mm target mesh and 30 s time steps. On the
same 61 thermal frames, Saafi and Bisby predict first failure at 23.230
and 35.238 min, respectively. Their 60 min resistances are 22.144 and
63.424 kN·m. These values exercise the solver and interpolation on an
illustrative project. They are separate from the thesis and furnace cases.

## One-way shear on the reduced section

PYRO-41. In Rust, `mechanics::shear::Shear::aci(project, mesh)` prepares
the calculation for longitudinal GFRP and hybrid layouts, with the same
21–50 MPa concrete range as flexure. `point`, `trace` and `series` accept
the same nodal fields as the steel shear method. Positive moment selects
bottom tension, negative moment selects top tension and zero or missing
moment requires both. An unresolved direction blocks the envelope and
interrupts failure interpolation. Complete loss of concrete or active
tension reinforcement gives zero. The first undershoot is interpolated
for positive shear demand. There is no fire classification from this check.

### Geometry and cracked stiffness

Calcina uses two neutral axes. Ultimate equilibrium gives the depth
`x_u` for the M3 point P calculation. The active bars carrying tension at
that equilibrium define `d` by their area centroid. For each vertical leg,
measure `min(2.5(h − d), (h − x_u)/3, h/2)` from the retained tension
face. Negative `h − d` leaves P unresolved. A section without stirrups
needs no P.

For `k_cr`, solve elastic equilibrium independently. At depth `x` from
the retained compression face, integrate the actual concrete polygons
from the face to `x`. Their first moment about the trial axis is
`x A_c − Q_c`, where `Q_c` is measured inward from the face. Add
`Σ A_tr,i (x − d_i)` with these transformed areas in the fire model.

- In tension use `A_i E_i(T_i)/E_c` for active bars.
- In compression, GFRP adds zero. Steel contributes its transformed area
  less its own area when its centre lies in retained concrete.

Newton steps use the total transformed area as the derivative. A step
outside the bracket falls back to bisection. The absolute residual must
be at most 1e-12 times the sum of absolute contributions within 60 steps.
Use `k_cr = clamp(x_cr/d, 0, 1)`. The minimum retained width from `x_cr`
to `d` is capped at the original web width. One-way slabs use a 1 m strip.

### Leg strengths and resistance

Supply `stirrups.f_fb_mpa` for GFRP stirrups as the **design** bend strength
at 20 °C, with `0 < f_fb ≤ f_fu`. Missing values leave v3 thermal and
flexural calculations available. The [example](../../examples/hybrid-astm.json)
uses an illustrative 450 MPa. Steel stirrups omit the field.

Calcina applies the stirrup model independently at each P. For GFRP use
`min(k_f(T) f_fb, 0.005 k_E(T) E_f)`. Sharing the straight-bar temperature
factor with the bend is a fire assumption. For steel use EC2 curve 3 at P
times `f_yk`. Using this stress in the same vertical-leg equation is a
hybrid assumption. The EC2 truss angle has no role here.

Sum the hot leg forces and divide by spacing to obtain `q` [N/m].
For the size factor compare `q` to `b_w max(0.062 √f′c, 0.35) × 10⁶`
with width in m and strength in MPa. This comparison extends the uniform
minimum-area rule to unequal leg temperatures and avoids division by zero.
The [SI expressions](#verified-in-the-si-extract) give `V_c` and the
separate web limit. Trace both `V_n = V_c + q d` and the limit. Report
their minimum with φ = 1. This is a section resistance calculation for
zero axial load and torsion. It does not check detailing, bond or development.

### Shear hand checks

The [unit tests](../../../crates/core/src/mechanics/flexure/shear/aci.rs)
use a 300 × 500 mm rectangle, 30 MPa concrete, 4Ø20 GFRP at d = 460 mm,
two Ø8 legs at 150 mm spacing and Saafi properties. Both GFRP moduli
are 50 GPa and the bend design strength is 300 MPa. For the uncut
rectangle use R22.5.5.1(a,b) with `A_f = 400π` mm² and
`E_c = 25742.9602` MPa. P lies 100 mm above the bottom at horizontal
coordinates 30 and 270 mm. The imposed field `T = 75 + 5x/6` in °C
with x in mm gives 100 and 300 °C at P. The mean longitudinal modulus
factor is 0.75.

| Case | k_cr | λ_s | V_c [kN] | Legs [kN] | Resistance [kN] |
| --- | ---: | ---: | ---: | ---: | ---: |
| 20 °C, GFRP at 250 MPa per leg | 0.171220 | 1 | 54.355646 | 77.073740 | 131.429386 |
| Imposed field, GFRP at 225 and 75 MPa | 0.150154 | 0.839181 | 41.863880 | 46.244244 | 88.108124 |
| Imposed field, steel at 500 and 400 MPa | 0.150154 | 1 | 49.886571 | 138.732732 | 188.619302 |
| Left 5 mm removed, cold bars, no legs | 0.172529 | 0.839181 | 45.196806 | 0 | 45.196806 |

The hot GFRP forces total `16π(225 + 75)` N, below the 15750 N minimum
per stirrup. From cold to hot in one minute, the 110 kN crossing occurs
at 0.494662 min. Peak relative error across the hand checks including
geometry and interpolation was 8.89e-16, with a regression bound of 1.12e-15.

On the [ASTM E119 integration run](../../../crates/core/tests/aci_flexure.rs)
above, adding 75 kN shear demand gives a shear crossing at 33.350 min
and 27.836 kN at minute 60. This is an illustrative numerical check.
See the [furnace measurements](#furnace-measurements) for the thermal checks.

## Anchorage temperature — PYRO-42

[Rosa et al. (2023), “Anchorage zones”, Figs. 9–10](https://www.pure.ed.ac.uk/ws/portalfiles/portal/354472262/Manuscript_JCC_State_of_the_art_fire_GFRP_RC.pdf)
review cool ends, continuity and bond slip. [Nigro et al.](https://www.concrete.org/publications/internationalconcreteabstractsportal.aspx?id=51682460&m=details)
tested bent ends in slabs. [McIntyre (2019)](https://era.ed.ac.uk/items/2059fb4e-355d-4f68-804c-898dceec729f)
measured end temperatures in locally heated beams. End protection and
embedment affect the outcome even when the heated span exceeds the resin's
glass transition temperature.

**Calcina decision.** Check each longitudinal GFRP row independently.
The result is a thermal warning. It cannot establish bond capacity and
leaves flexural and shear failure times unchanged. Steel retains M3's
assumed anchorage. Stirrups are outside this check.

### Input and evidence

In Rust, `mechanics::anchorage::Anchorage::new(project, mesh)` caches the
same bar-centre interpolation weights as flexure. Call `series` with one
`EndFields` entry for every minute from zero through `duration_min`.
Each entry holds separate `start` and `end` fields [°C] in the same mesh
node order. The caller supplies one representative cross-section per
anchorage zone. The 2D span solve supplies neither end. The fields are
runtime inputs and the project file remains at v3.

Keep missing minutes in place. Use `None` for a missing field and
`EndFields::default()` for two missing fields. A supplied field must
contain one finite temperature per node. A malformed field is an input
error even if the other end already triggered a warning.

The result groups rows by bottom and top face. The row index counts all
rows on that face, including steel. Each end records the hottest bar
centre per minute, the first missing minute and the first observed
minute at or above the row's `t_g_c`. Bar indices start at zero within
each row. A tie keeps the first bar. One-way slabs sample the thermal
strip centre. The row result follows these rules in order.

| Status | Condition |
| --- | --- |
| `reached` | At least one observed end temperature reaches or exceeds T_g. Keep the earliest such minute through cooling, even with gaps at either end. |
| `unevaluated` | No known reach and either T_g or any end sample is missing. |
| `below_tg` | T_g is known and every sample at both ends is strictly below it. |

The time is an integer observation. There is no interpolation across
minutes. A gap before a warning can conceal an earlier crossing.

### Imposed temperature fields

The [unit tests](../../../crates/core/src/mechanics/anchorage.rs) use a
300 × 500 mm beam with a 14 × 17 cell mesh. Only the start anchorage
heats up. Coordinates are in metres and temperatures in °C.

| Minute | Imposed field at the start | Hottest bottom bar | Temperature |
| --- | --- | --- | ---: |
| 1 | `25 + 350x + 50y` | Right, (0.26, 0.04) | 118 °C |
| 2 | `130 − 500 abs(x − 0.15) − 100y` | Middle, (0.15, 0.04) | 126 °C |

With T_g = 110 °C the bottom row first reaches the threshold at minute 1.
The upper GFRP row reaches 115 °C and remains below its own 120 °C threshold.
The peak absolute interpolation error was 2.8422e-14 °C, with a regression
bound of 3.6e-14 °C. Uniform fields test equality, including at minute zero.

In the [ASTM E119 integration test](../../../crates/core/tests/aci_flexure.rs)
a span bar exceeds 110 °C by minute 60. The warning remains unevaluated
without end fields. Two 20 °C ends give `below_tg`. Imposing 120 °C at
one end only at minute 5 gives `reached` at minute 5. Removing T_g leaves
both mechanical demand checks unchanged.

## Mechanical comparisons

PYRO-45. [Comparison](../../../crates/core/src/mechanics/comparison.rs)
borrows a base project, its mesh and one nodal temperature field [°C] per
minute, including minute zero. The caller supplies the history generated
for that project. The constructor checks frame count, node count and
finite temperatures. Each mechanical run locates its own bar centres.

```rust
use calcina_core::mechanics::comparison::{Comparison, Parameter, Row};

let study = Comparison::new(&base, &mesh, &frames)?;
let variants = study.variants(&alternative)?;
let models = study.models()?;
let points = study.sweep(Parameter::AxisDistanceMm(Row::Bottom(0)), &[35.0, 40.0, 50.0]);
```

- **Variants.** A is the base project. B can change reinforcement,
  materials and actions. Both must have the same section, effective face
  exposures, fire and duration. Explicit default exposures are equivalent
  to omitted ones. Steel uses EC2 Annex B.1 and Annex D. Longitudinal
  GFRP, including hybrids, uses the ACI checks. GFRP stirrups alone do
  not qualify a steel layout for the ACI method.
- **Models.** A sets every GFRP row and stirrup to Bisby and B sets them
  to Saafi. Steel and the input project stay unchanged.
- **Differences.** Subtract A from B at every minute for both signed moments
  [N·m] and the governing shear [N]. If either value is unknown the
  difference is absent. Each variant uses its own actions, including the
  sign of the moment for shear. Report Δt [min] only for identical actions
  and two established first failures.
- **Sweeps.** Each value starts from the original project. Select a row by
  face and zero-based index for axis distance [mm], diameter [mm], bar
  count or GFRP design strength [MPa]. Changing diameter keeps the axis
  fixed. Cylinder strength [MPa] applies to the whole section. Counts must
  be positive integers. The result retains input order, duplicates and
  individual errors, and keeps only failure times for valid points.

The first failure uses active bending and shear demands. Zero and absent
actions contribute no time. A tie identifies both checks. A gap at minute
k leaves the first failure indeterminate unless another check has already
failed by k − 1. Missing GFRP bend strength leaves the bending curve
available. With positive shear demand, shear and combined failure times
are then indeterminate from minute zero. Anchorage warnings remain separate.

### Single-run checks

The [integration tests](../../../crates/core/tests/aci_flexure.rs) use
the [hybrid example](../../examples/hybrid-astm.json), 150 kN·m sagging
and 75 kN shear, 12 mm mesh and 30 s time steps. Each comparison uses
one 61-frame ASTM E119 history. The model check compares every resistance
sample against independently configured calculations.

| Model on all GFRP | Flexure [min] | Shear [min] | First failure |
| --- | ---: | ---: | --- |
| A · Bisby | 35.238 | 33.350 | Shear |
| B · Saafi | 23.230 | 29.623 | Flexure |

Δt = −10.119522 min. The regression checks the rounded −10.1195 min
within 0.000028 min. Each sweep below retains the original mix of Saafi
bottom bars and Bisby stirrups. The flexure and shear crossing times
match the corresponding standalone calculation exactly before rounding.

| Changed input | Flexure [min] | Shear [min] |
| --- | ---: | ---: |
| Bottom axis 50 mm | 31.263 | 33.959 |
| Bottom diameter 18 mm | 27.740 | 33.350 |
| Four bottom bars | 29.617 | 33.350 |
| Concrete 40 MPa | 23.462 | 35.626 |
| Bottom GFRP strength 800 MPa | 17.117 | 33.350 |

Run `cargo test -p calcina-core --lib mechanics::comparison` for the
edge cases and `cargo test -p calcina-core --test aci_flexure -- --nocapture`
for the example.

## SCBEAM regressions

PYRO-43. The [nine Rust tests](../../../crates/core/tests/scbeam.rs) follow
the seven entries in SCBEAM's `CLAUDE.md` lines 47–53. Run
`cargo test -p calcina-core --test scbeam` from the repository root.
The numerical checks use the SI references above and the EC2 clauses
below. The Java results identify the defects. They are separate from
the validation of the thesis beams in PYRO-44.

### Historical setup

The legacy observations came from running the original `Calculos` and
`Estructura` classes at commit `662eca5ed9c98c307499f27c43a503481b23ccee`
under JDK 21 with JavaFX Base 21.0.5. A temporary driver constructed
the following inputs directly, without the UI or the synthetic CSVs.

- Use a 30 × 50 cm rectangle and 60 × 100 cells at 0.5 cm pitch.
  At key 0.0 set each cell and longitudinal bar to 20 °C unless stated.
  Use exposure `p`, glass type `v`, longitudinal modulus 50000 MPa and
  Ø0.8 cm stirrups at 15 cm with modulus 50000 MPa. Set the clear cover
  to the bottom axis distance less stirrup diameter and half the bar diameter.
- Enter 1000 MPa in SCBEAM. Its exposure multiplier gives 800 MPa.
  Supply 800 MPa directly as the GFRP design strength in Calcina. The
  Rust tests use Saafi with the thesis cold endpoint. The illustrative
  GFRP bend strength is 400 MPa. Calcina uses 15 mm maximum aggregate
  size so the 20 mm clear gap in case 3 fits.
- Call `bendingMethod` for cases 1–3. For case 4 call
  `calculateEffectiveHeight(42, 8)` and `cuttingMethod(beam, 'p')`.
  For cases 5–6 impose the temperatures below at cell centres and
  call the named geometry and material methods. For case 7 use steel
  stirrups of type `s`, 500 MPa and 200000 MPa with longitudinal GFRP.

### Observations and reference checks

Dimensions below are in mm. The common full depth is 500 mm.
The [flexure checks](#numerical-checks) give the independent Whitney
quadratic and rupture integration. The [shear checks](#shear-hand-checks)
explain the transformed section, leg forces and units.

| Issue | SCBEAM observation | Reference and Calcina result |
| --- | --- | --- |
| 1a. Whitney factor | At 35 MPa, 4Ø20 at d = 460, `bendingMethod` resets β₁ to 0.85 and returns 303.011712 kN·m. | ACI 440.11-22 Table 22.2.2.4.3 gives 0.80. Equilibrium gives c = 97.787466 mm and 293.862972 kN·m. |
| 1b. Moment units | At 35 MPa, 2Ø16 at d = 460, the rupture branch stores 13512.319675 kN·cm. Only the crushing branch converts to kN·m. | Both Rust branches return N·m. The rupture reference is 141.755850 kN·m and the R22.3.1.1 comparison is 138.635375 kN·m. |
| 1c. Iteration limit | The rupture loop at `Calculos.java:157` has no upper bound. This is a source observation. The preceding run converged. | The solver allows 128 bisections. A deliberately discontinuous test block skips equilibrium. The test counts evaluations including two possible bracket probes and requires `DidNotConverge`. |
| 2. Layer index | With 2Ø16 followed by 1Ø16, `calculateDFs` reads index 1 of a one-bar row and throws `IndexOutOfBoundsException` at line 325. | At 35 MPa with axes at 40 and 81, the active area centroid gives d = (2 × 460 + 419)/3 = 446.333333 mm. Calcina computes positive shear resistance. |
| 3. Bar depths | At 28 MPa, two rows of 4Ø10 at d = 460 and 430, `tensionXBarra` uses 460 for every stress. The moment is 197.431648 kN·m. | ACI §§22.2.1.1–2 and 20.2.2.1 give tensile stress magnitudes 761.167709 and 701.743728 MPa at c = 75.727003 mm. Summing the forces at their own depths gives 190.004982 kN·m. |
| 4. Fixed modulus | At 28 MPa, 4Ø20 at d = 420, changing E_f from 50 to 70 GPa leaves V_c at 48.325739 kN and the rounded effective height at 140 mm. | R22.5.5.1(a,b) gives k_cr = 0.181204 and 0.210530. Table 22.5.5.1 gives V_c = 50.742026 and 58.953829 kN. The two ultimate axes place P at 133.421724 and 128.288153 mm above the bottom. |
| 5. Width restoration | Three hot cells reduce the width to 285. `setOriginalWidth` restores only 10 of the 15 mm lost, leaving 295. | Each 500 °C cut starts from the original mesh. Cold, heated and cold frames give widths of 300, 285 and 300 mm and equal first and last resistances. |
| 6. Concrete reduction | `calculoDeKc` gives 0.54 at both 600 and 650 °C and 0.30 at 700 °C. For the vertical ramp below it applies 0.85 to the whole section. | [EC2 Table 3.1](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=22) gives 0.45, 0.375 and 0.30 for siliceous aggregate with linear interpolation. The ramp leaves 0.12 m² at the original 35 MPa under [Annex B.1](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=74). |
| 7. Steel | With 4Ø20 GFRP at d = 460 and 35 MPa concrete, steel stirrups give zero from `getFuerzaDeTensionActual` and zero transverse contribution. | At 20 and 500 °C [EC2 Fig. 4.2a](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=34) curve 3 gives 500 and 285 MPa. Calcina's hybrid rule gives 154.147480 and 87.864063 kN. |

### Differences between methods

- Converting the historical rupture result to 135.123197 kN·m fixes
  only its units. SCBEAM applies k_f(20) = 0.95 and a different concrete
  law. In case 4 its shear coefficient and its axis for locating P also
  differ. The regression checks sensitivity to E_f in both calculations.
- In cases 5 and 6 use x from the left and y from the bottom in metres.
  The lateral field `max(20, 650 − 10000x)` reaches 500 °C at x = 0.015 m.
  The vertical field `620 − 1200y` averages 320 °C and reaches 500 °C
  at y = 0.1 m. The EC2 steel calculation checks the retained concrete
  separately from the pointwise material law. The thesis's linear rule
  and compression-zone average are outside this method.
- Case 7 holds longitudinal GFRP at 20 °C and heats the legs at P.
  The Rust test also checks [EC2 Table 3.2a](https://www.phd.eng.br/wp-content/uploads/2015/12/en.1992.1.2.2004.pdf#page=26)
  at 500 °C. The high-strain strength and modulus factors are 0.78 and
  0.60 for hot-rolled steel, 0.67 and 0.40 for cold-worked steel.

The peak relative error against unrounded independent values was
1.308e-9 in case 1a. The suite sets a group limit of 1.64e-9.

## Beam comparisons

PYRO-44 compares nominal section capacities against earlier calculations
and temperatures against two furnace tests. All differences below are
Calcina minus reference. A passing test bounds changes in these results.
The thresholds are regression limits, with no implied design accuracy or
certified fire rating.

Run from the repository root. Add `--include-ignored` after `--` to include
the slower mesh and time refinement checks.

```sh
cargo test -p calcina-core --lib shear::thesis -- --nocapture
cargo test -p calcina-core --test abbasi_hogg -- --nocapture
```

The [thermal solver](../../thermal-solver.md) starts at 20 °C. All beams
use fire on the soffit and both sides, ambient air at the top, emissivity
0.7, and convection coefficients of 25 and 4 W/(m²·K), respectively.
The concrete uses EC2 lower conductivity, density 2300 kg/m³ at 20 °C and
1.5% moisture. These are Calcina defaults. The original SuperTempCalc
fields are unavailable. The nominal mesh spacing is 10 mm with a 30 s
step. Halving the spacing and quartering the step to 7.5 s reduces both
the spatial and backward Euler time errors together.

### Thesis flexure

The 2021 CUJAE thesis, §3.2.1, Table 16 and Fig. 26 (pp. 42–43), and the
[EXCO poster](https://exco.webs.upv.es/exco22/46-PosterEXCO22.pdf)
point to the same beam geometry. [Yu and Kodur, SiF 2012, pp. 785–794](https://www.structuresinfire.com/corpo/conferences/sif12.pdf#page=807)
separate their validation beams I–II from numerical cases III–V. Table 1
and §5.1 identify IV as the GFRP case despite swapped labels in §5.2.

| Input or result | Thesis | Yu and Kodur, beam IV |
| --- | --- | --- |
| Section, concrete, tension | 305 × 533 mm, 34.5 MPa, 8Ø16 GFRP | Same, two layers of four |
| Cover, compression | 38 mm, top bars unspecified in Table 16 | 38.1 mm, 2Ø12.7 steel |
| GFRP strength and modulus | 620 MPa, 44.8 GPa | 634 MPa, 46.4 GPa |
| Fire | ASTM E119 | ASTM E119 on three sides |
| Outcome | At 70 min, 125.6 kN·m reference vs 129.5 kN·m calculated | 70 min predicted, measured entry blank. Fig. 6b gives a curve, without the exact 125.6 value. |

The [Rust tests](../../../crates/core/src/mechanics/flexure/shear/thesis.rs)
use the thesis properties and no compression reinforcement. They borrow
the geometry from [Fig. 5b](https://www.structuresinfire.com/corpo/conferences/sif12.pdf#page=808).
With the origin at the bottom left, each row has centres at x = 58, 121,
184 and 247 mm. The axes are 58 and 109 mm above the soffit. The drawing
labels the GFRP as #6 while the thesis and paper text specify Ø16.
The fixture uses the dimensioned axes directly and adds no further cover.
Since project v3 also uses each row's depth as its side inset, the test
places the second row in the prepared section and recomputes its thermal
interpolation weights. This leaves the file format unchanged.

| Model at 70 min | 10 mm [kN·m] | 5 mm [kN·m] | 10 mm vs 125.6 [kN·m] | 10 mm vs 129.5 [kN·m] |
| --- | ---: | ---: | ---: | ---: |
| Saafi with thesis cold endpoint | 123.921 | 124.405 | −1.679 (−1.34%) | −5.579 (−4.31%) |
| Bisby sensitivity | 237.732 | 238.370 | +112.132 | +108.232 |

The bottom row reaches about 351 °C at the corners and 228 °C inside.
The upper row reaches 235 and 88 °C respectively. Changing only the
reduction law on that same field changes capacity by 113.81 kN·m.
The Saafi checks bound the two absolute differences at 2.10 and 6.98 kN·m.
The numerical limits of 0.61 and 0.80 kN·m for the two laws come from
the 0.484 and 0.638 kN·m changes on refinement.

These are fixed-time comparisons. In the paper, Table 1 gives 6.01 m span and
27 kN/m, while Fig. 5 shows 6100 mm and the text describes a 50% load
ratio with 264 kN·m cold capacity. The load ambiguity precludes a unique
failure-time comparison. The cited GangaRao and Vijay (1997)
reference could not be tied to a furnace record. Yu and Kodur [22] cite
a 2007 design book by GangaRao, Taly and Vijay. The thesis Table 16
caption's [48] points to a software book.

### Thesis shear

The [shear fixture](thesis-shear.json) transcribes Tables 17–18 in §3.2.2 (pp. 44–45).
Section dimensions are width and height. Links are diameter and spacing.
Both historical columns are calculations. “EC-2” is the thesis label for
its implementation. “Saafi” is the historical comparison method. Calcina
uses the [ACI shear calculation](#one-way-shear-on-the-reduced-section)
with the Saafi **material law** in both fire scenarios.

All beams use 25 MPa concrete and GFRP with 800 MPa strength and 50 GPa
modulus in both directions. The reconstruction assumes the following.

- Use 800 MPa as the design input. For two vertical legs assume a design
  bend strength of 360 MPa from SCBEAM's 0.45 ratio. Apply the hot bend
  and strain limits at each P. The thesis gives no bend strength.
- Measure clear cover to the outside of the link. Place one row at cover
  plus link diameter plus the outer bar radius. Assume two outer Ø20s and
  a central Ø16 on the same axis for beam 6. The test changes the central
  diameter after layout since v3 accepts one diameter per row.
- Use a positive moment only to select bottom tension. No shear demand or
  anchorage temperatures are inferred. Use ASTM E119 as in Table 16 and
  repeat with ISO 834 because Table 17 leaves the curve unspecified.

All values after the time column are in kN. Δ uses the 10 mm E119 result.

| Beam | min | EC-2 | Saafi | E119 | Δ EC-2 | Δ Saafi | ISO 834 | E119, 5 mm |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 45 | 24.19 | 25.56 | 30.09 | +5.90 | +4.53 | 29.33 | 30.81 |
| 2 | 45 | 25.63 | 27.09 | 35.23 | +9.60 | +8.14 | 34.51 | 35.90 |
| 3 | 45 | 40.12 | 42.41 | 47.04 | +6.92 | +4.63 | 46.05 | 50.03 |
| 4 | 45 | 38.54 | 40.66 | 45.17 | +6.63 | +4.51 | 44.24 | 45.94 |
| 5 | 45 | 36.58 | 38.53 | 42.83 | +6.25 | +4.30 | 41.99 | 43.53 |
| 6 | 45 | 53.72 | 57.15 | 64.05 | +10.33 | +6.90 | 58.04 | 65.18 |
| 7 | 60 | 16.72 | 21.24 | 31.63 | +14.91 | +10.39 | 29.63 | 32.78 |
| 8 | 60 | 19.46 | 24.47 | 34.03 | +14.57 | +9.56 | 32.06 | 35.07 |
| 9 | 60 | 24.53 | 27.48 | 35.94 | +11.41 | +8.46 | 34.10 | 36.99 |
| 10 | 70 | 11.88 | 27.45 | 41.90 | +30.02 | +14.45 | 41.64 | 41.93 |
| 11 | 70 | 50.82 | 56.95 | 73.51 | +22.69 | +16.56 | 71.65 | 74.48 |
| 12 | 70 | 79.29 | 83.01 | 99.57 | +20.28 | +16.56 | 98.24 | 100.30 |

Calcina exceeds both historical columns in every case. The mean absolute
differences from EC-2 and Saafi are 13.29 and 9.08 kN under E119, and
11.67 and 7.46 kN under ISO 834. The largest relative gap to Saafi under
E119 is +52.6% for beam 10. Changing the fire alone leaves substantial
differences. The original nodal fields would be needed to isolate thermal
and mechanical contributions.

- Beam 3 changes by +2.99 kN on refinement. P drops from about 301.5
  to 298.4 °C. The legs then meet the hot minimum and λ_s changes from
  0.9098 to 1. The other rows change by at most 1.143 kN.
- Beam 6 crosses the same minimum when switching fire curves. P rises
  from about 298.3 to 301.7 °C and λ_s drops from 1 to 0.8439.
- Beam 10 reaches 416.59 and 416.52 °C at P under E119. Saafi gives
  zero leg strength. All 41.90 kN come from the concrete contribution.

The tests bound peak historical differences at about 1.25 times the
observed maxima and check each reported 10 mm result within 0.006 kN
(largest rounding difference 0.00478 kN). The E119 refinement limits are
3.74 kN for beam 3 and 1.43 kN for the other rows.

### Furnace measurements

[Abbasi and Hogg (2006)](https://doi.org/10.1016/j.compositesa.2005.05.029)
tested two 350 × 400 mm beams with a 4.25 m clear span, 40 kN applied at
four points and a BS 476 Part 20 furnace on three sides. Their longitudinal
GFRP products differ. Beam 1 had GFRP stirrups and beam 2 had steel.
The [integration test](../../../crates/core/tests/abbasi_hogg.rs) uses
ISO 834 as a proxy for the furnace gas history. Both beams share one
temperature field since this solver ignores reinforcement in heat transfer.

The authors classified the increase in deflection as failure at 128 min
for beam 1 and 94 min for beam 2 (Fig. 7 and Table 6). Heating continued to
143 and 104 min respectively. The [digitized data](abbasi-hogg.json) stop
at the last 15 min interval before failure. The reported end-of-heating
averages differ from the maxima in Fig. 11. The tests omit those averages,
the separate 120 min entry for beam II in Yu and Kodur and the stirrup
averages in Fig. 12, which do not measure point P.

#### Reproducing the readings

Use the [full paper, p. 1148](https://www.barton.com.ar/assets/pdf/normas/ensayoFuego.pdf#page=7).
The axes below use the PDF's own coordinates in points, origin at the
bottom left of the 595 × 794 pt page. Read the vector paths, interpolate
linearly between adjacent vertices or across dash gaps, then round to
the nearest 5 °C. A missing reading is `null`.

- Fig. 10 shows beam 1 at 80 mm from the bottom. Read each curve at
  mid-width (x ≈ 183.5 pt). Convert y = 130.296–270.108 pt to 0–1200 °C.
  The sensor is at (175, 80) mm in the model. The paper describes
  position B at mid-span in §5 and averaged readings in the caption.
- Fig. 11 shows the maximum instrumented bar temperature. Map
  x = 352.620–536.191 pt to 0–165 min and y = 252.168–342.444 pt to
  0–600 °C. Read the solid line for beam 1 and the centres of the dashes
  for beam 2. Half the solid stroke spans about 4.7 °C. This is a scale
  for reading uncertainty, separate from thermocouple and placement errors.
- Reconstruct the x, y and z sensors in Figs. 1b and 5 at horizontal
  coordinates 75, 175 and 275 mm. Assume five symmetrically spaced
  bottom bars at 50 mm pitch with centres 400 − 325 = 75 mm above the
  soffit. Using the effective depth for the individual centres is an
  approximation. Sample the maximum of these three points. A single
  section cannot resolve differences between longitudinal stations.

| Time [min] | Concrete 1 [°C] | Calcina concrete [°C] | Bars 1 [°C] | Bars 2 [°C] | Calcina bars [°C] |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 15 | — | 22.97 | 75 | 30 | 29.19 |
| 30 | 80 | 43.01 | 100 | 100 | 74.35 |
| 45 | — | 72.78 | 165 | 160 | 127.96 |
| 60 | 100 | 103.62 | 230 | 205 | 191.74 |
| 75 | — | 136.06 | 275 | 230 | 252.57 |
| 90 | 115 | 170.62 | 310 | 260 | 306.65 |
| 105 | — | 205.28 | 355 | — | 355.23 |
| 120 | 180 | 238.73 | 400 | — | 399.31 |

| Series | Samples | Mean absolute difference [°C] | Largest signed difference by magnitude [°C] | Mean / peak regression limits [°C] |
| --- | ---: | ---: | ---: | ---: |
| Beam 1 concrete | 4 | 38.74 | +58.73 at 120 min | 48.5 / 73.5 |
| Beam 1 bars | 8 | 21.68 | −45.81 at 15 min | 27.1 / 57.3 |
| Beam 2 bars | 6 | 23.50 | +46.65 at 90 min | 29.4 / 58.4 |

Refinement changes the concrete and bar samples by at most 1.03 and
3.61 °C respectively. This is small relative to the peak discrepancies.
The authors report cracking and spalling. Neither is represented in the
thermal model. The comparison does not establish a mechanical failure
time or a common experimental tolerance for the two products.

### Other published tests

The PYRO-35 review followed references from the thesis and
[Rosa et al., Table 3](https://doi.org/10.1061/JCCOF2.CCENG-4268).
Criteria were internal GFRP reinforcement, heating under load and enough
detail to distinguish a measured outcome from a model prediction.

| Source | Evidence and use |
| --- | --- |
| [Sadek et al. (2005)](https://research.uaeu.ac.ae/en/publications/fire-resistance-testing-of-concrete-beams-reinforced-by-gfrp-reba/) | Two GFRP beams and a steel control. Rosa et al. report ASTM E119 and 30–45 min. Obtain specimen details and reconcile load definitions before using individual times. |
| [Nadjai et al. (2005)](https://pure.ulster.ac.uk/en/publications/fire-performance-of-concrete-beams-reinforced-with-frp-bars-3/) | The abstract describes numerical analysis using earlier experiments. Avoid counting these twice. |
| [Rafi et al. (2011)](https://doi.org/10.1260/2040-2317.2.2.91) | Furnace series including GFRP. The authors use 500 °C bar temperature as a stopping criterion. Compare temperatures separately from loss of structural capacity. |
