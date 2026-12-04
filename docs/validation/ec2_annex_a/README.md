# Validation against EN 1992-1-2:2004 Annex A

Status: **slab and beam pass at every point** (slab 54 points, beam 49, rule below).

Test: `crates/core/tests/annex_a.rs`. Run with
`cargo test -p pyrosec-core --test annex_a -- --nocapture` to see every point.

## Source

EN 1992-1-2:2004, Annex A (temperature profiles), standard fire (ISO 834):

- Figure A.2, page 64: slab h = 200 mm, one face exposed, R30 to R240.
- Figures A.7 (R60, R90) and A.8 (R120), page 67: beam h × b = 600 × 300 mm,
  three faces exposed (quarter section).

Annex A assumptions (page 63, A(2)): moisture content u = 1.5 %, lower-limit
thermal conductivity (§3.3.3), emissivity 0.7, convection coefficient
25 W/(m²·K).

## Digitization

Figures were digitized by Pyrosec from a 300 dpi render, using the gridlines for
piecewise calibration. Data and uncertainty notes are in `slab_200.csv` and
`beam_600x300.csv` (header comments).

- Slab: temperature at fixed depths, about ±5 °C (line width). Depth 60 mm is
  omitted (curve labels overlap). The figure also shows R30 although its title
  says R60 to R240.
- Beam: each row is the point where an isotherm crosses a scan line (y = 250 mm,
  x = 130 mm, and y = 50 mm for the corner zone). Position uncertainty about
  ±0.5 mm (±1 mm for R120, light print, and rows marked `visual` or `visual-recheck`).
  Points closer than 5 mm to a surface are excluded.

## Model

- Material: `Ec2Concrete { moisture: 1.5, rho_20: 2300 }`, T0 = 20 °C.
- Exposed faces: ISO 834, h = 25 W/(m²·K), ε = 0.7.
- Unexposed faces: h = 4 W/(m²·K), ε = 0.7, gas 20 °C. The Annex text says
  nothing here; this is the Pyrosec rule (EN 1991-1-2 §3.1). Symmetry planes are
  insulated.
- Slab: strip `Mesh::rectangle(0.01, 0.2, 1, 100)` (2 mm through the thickness),
  bottom exposed, top unexposed, sides insulated.
- Beam: half section by symmetry, `Mesh::rectangle(0.15, 0.6, 30, 120)` (5 mm),
  left (side face) and bottom exposed, right = symmetry, top unexposed.
- dt = 30 s. Fields are sampled with linear (barycentric) interpolation on the
  triangle that contains the point (checked on a linear field in the test).

## Tolerance rule

|T_solver − T_ref| ≤ max(5 % of T_ref, 25 °C) at every point. Reason: the
reference is read off a printed figure (±5 °C slab, ±0.5 mm position, which is
several °C where gradients are steep), and the Annex curves come from a different
program with its own discretization. 5 % alone is too tight below 500 °C; 25 °C
alone is too loose above 500 °C. The regression bound is about 1.25× the measured
maximum per case.

## Measured errors (T_solver − T_ref, °C)

| Case | Points | Max abs | Mean abs | Worst point |
| --- | --- | --- | --- | --- |
| Slab 200 mm | 54 | 9.7 | 2.9 | 240 min, depth 20 mm (+9.7) |
| Beam 600 × 300 (scan lines y = 250, x = 130, y = 50) | 49 | 23.8 | 7.0 | 120 min, x = 45.5, y = 250 (+23.8) |

Corner-zone points (R120, y = 50): x = 34.2 (700 °C) +8.4, x = 48.8 (600 °C) +21.3, x = 77.6 (500 °C) +9.7.

By time (max / mean abs):

| Time | Slab | Beam |
| --- | --- | --- |
| 30 min | 6.6 / 2.1 | |
| 60 min | 3.2 / 1.8 | 9.1 / 2.9 |
| 90 min | 6.8 / 2.5 | 9.8 / 3.9 |
| 120 min | 5.4 / 3.6 | 23.8 / 12.7 |
| 180 min | 6.0 / 2.6 | |
| 240 min | 9.7 / 4.5 | |

Test bounds: slab 12.5 °C, beam 30 °C.

## Refinement sensitivity (beam, all 49 points, max / mean abs vs Annex A)

Run once with
`cargo test --release -p pyrosec-core --test annex_a -- --ignored --nocapture`.

| Mesh (cells) | dx | dt | Max | Mean |
| --- | --- | --- | --- | --- |
| 15 × 60 | 10 mm | 30 s | 25.39 | 7.21 |
| 30 × 120 | 5 mm | 30 s | 23.80 | 7.02 |
| 60 × 240 | 2.5 mm | 30 s | 23.77 | 7.02 |
| 30 × 120 | 5 mm | 60 s | 23.86 | 7.01 |
| 30 × 120 | 5 mm | 15 s | 23.76 | 7.04 |

The error does not change with mesh or dt: it is not discretization error.

## Provenance note: corner-zone correction

The three R120 corner-zone points (scan line y = 50 mm) were first assigned one
isotherm too low (600/500/400 °C instead of 700/600/500 °C), because the "500"
and "600" curve labels in Figure A.8 sit on top of the curves. It was found
because the solver was about +110 °C above the reference on exactly those three
points, independent of mesh and dt, and because they were inconsistent with the
x = 130 scan (solver 427.6 °C at x = 130, y = 50, yet a 400 °C isotherm at
x = 77.6 mm). A 500 dpi visual re-check of the corner fixed the assignment
(positions unchanged; rows marked `visual-recheck`). No solver or physical
parameter was changed.

Because that relabel was done after seeing the solver mismatch, it was flagged
in review as post-hoc. An independent blind re-read was therefore performed by
a separate reader with no access to the repository or to any solver values,
using only the 500 dpi crop of Figure A.8. Blind result along y = 50 mm:
1000 °C at x ≈ 3 mm, 900 at ≈ 11, 800 at ≈ 20.5, 700 at ≈ 33 (±1.5), 600 at
≈ 50 (±3, crossing hidden under the "600" label glyph), 500 at ≈ 75 (±3); the
400 °C isotherm does not cross y = 50 within x < 105 mm. This independently
confirms the corrected assignment (34.2 → 700, 48.8 → 600, 77.6 → 500):
positions agree within the stated uncertainties.

## Known deviations

1. **R120 side scan (y = 250): solver +14 to +24 °C hotter** for 700 °C down to
   200 °C, close to the 25 °C limit (worst +23.8 vs 25 at 400 °C), while the
   x = 130 scan agrees within ±16 °C. R120 is light print (±1 mm); marginal,
   not investigated.
