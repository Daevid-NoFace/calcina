# Roadmap

Status of the project. Agents: read this file before starting, and update it
when a step finishes. Mark steps `[x]` and keep **Current step** accurate.

**Current step:** M1 done (v0.1.0 released). Next: plan M2 (section builder).

## M0: Toolchain and 1D solver (done)

- [x] Cargo workspace and `pyrosec-core` crate
- [x] LICENSE (AGPL-3.0-or-later), README crediting SCBEAM, `.gitignore`
- [x] `thermal1d`: `Material`, `Slab`, Thomas solver, backward-Euler `solve`
      with fixed-temperature faces
- [x] Validation against the semi-infinite erfc solution: max error 2.40 °C
      (31 nodes), 0.60 °C (61 nodes), convergence ratio 4.00
- [x] GitHub Actions CI: fmt, clippy `-D warnings`, test

## M1: Fire Lab (done, v0.1.0)

Rectangular section, ISO 834 fire, 2D FEM (T3, lumped mass, backward Euler,
Picard), an animated heat map in the browser, and validation against EC2
Annex A profiles. Tasks are tracked as `PYRO-1` to `PYRO-11` (`M1.n` = `PYRO-n`).

For each step: explain the numerical concept first, then implement it with its
acceptance test. Every step ends in an external check (analytical solution,
another solver or the standard). Definition of done as in `AGENTS.md`. Each step
is one commit; commits require the maintainer's permission.

### A. Linear 2D solver

1. [x] **Rectangular T3 mesh** (`mesh.rs`). `Mesh::rectangle(width, height, nx, ny)`,
   CCW triangles, boundary edges tagged by face.
   Check: counts, signed areas, total area, per-face boundary, node coordinates,
   diagonal split, invalid inputs.
2. [x] **Element matrices** (`thermal2d.rs`). T3 conductivity matrix K from
   shape-function gradients, lumped heat capacity C (ρ·c·A/3 per node), global
   assembly.
   Check: one element K against a hand calculation; K symmetric; rows of K sum
   to 0; Σ C = ρ·c·width·height.
3. [x] **Implicit time step with `faer`.** Backward Euler
   (C/dt + K)·Tⁿ⁺¹ = C/dt·Tⁿ, sparse Cholesky, fixed-temperature nodes.
   Check: uniform field preserved with insulated faces; a 2D strip with
   Dirichlet faces reproduces the M0 erfc case; `cargo build --target
   wasm32-unknown-unknown -p pyrosec-core` passes and runs in CI.
4. [x] **Convection per face + ISO 834** (`fire.rs`). Robin terms, h = 25 W/m²K
   exposed and 4 W/m²K unexposed.
   Check: ISO 834 values against an independent calculation; zero flux at equal
   temperatures; semi-infinite solid with a convective boundary against its
   analytical solution (Incropera 6th ed. §5.7, case 3).
   Measured: convective strip max error 1.57 °C vs analytical; h = 1e6 vs
   fixed 0.017 °C; corner mirror asymmetry (ISO 834 square, 60 min) 10.05 /
   3.26 / 1.03 / 0.32 °C at 12/24/48/96 cells per 0.3 m: it converges, so the
   single diagonal is kept. Quadrant-symmetric mesh rejected (removes the
   asymmetry but not the ~7 °C corner error); checkerboard rejected (interior
   lumped masses alternate 2/3 and 4/3 of hx·hy).

### B. End-to-end slice

5. [x] **WASM + Web Worker + basic heat map.** `crates/wasm` (wasm-bindgen) and
   `web/` (Vite, React, TypeScript, Tailwind, i18n ES/EN from day 1). Minimal
   form (b, h, exposed faces, duration) and an animated heat map on the linear
   solver.
   Check: builds and runs locally; heat map animates; UI switches ES/EN; CI
   builds the web app.
   Done: `solve` per-step observer; `contour::isotherm` (marching triangles);
   `simulate` returns one frame per minute, 500 °C isotherm and its depth on the
   axis. Measured (native release): default beam 300×500, 120 min ≈ 40 ms;
   worst case 2000×2000, 240 min ≈ 2 s, so the UI coalesces requests (one in
   flight, latest pending wins). Without radiation the beam's bottom face
   reaches 500 °C only at ≈ 66 min.

### C. Nonlinear physics

6. [x] **Radiation (ε = 0.7) + Picard iteration.** Kelvin in fourth powers. Picard
   defaults: converged when max |ΔT| < 0.01 °C, at most 50 iterations, explicit
   error on non-convergence, no damping until a test needs it.
   Check: zero flux at equal temperatures; flux direction; steady case against a
   hand calculation; linear case converges in one iteration; non-convergence
   returns `Err`.
   Done: `Boundary::Convection { h, emissivity, gas }`, secant coefficient
   h_r = εσ(Tg² + T²)(Tg + T) lumped per edge node; `solve` returns
   `Result<_, SolveError>`; no radiating face means one factorization and no
   loop. Between iterations only the diagonal changes, so faer's symbolic
   Cholesky is computed once and reused (numeric refactor per iteration).
   The wasm app now uses ε = 0.7 on all faces (h = 25 exposed, 4 unexposed).
   Measured: steady 1D case T_left = 910.8574 °C vs hand calculation 910.857
   (error 3.6e-4 °C); Picard path with ε = 0 equals the linear shortcut exactly
   (diff 0); at most 5 Picard iterations per step in the app case (300×500 mm,
   3 faces ISO 834, 120 min, dt 30 s). Wall time of that case: 0.81 s release,
   0.58 s dev (`opt-level = 2` in the workspace; at opt-level 0 it took 60-70 s
   because generic faer code is monomorphized in our crate). Before radiation it
   was ≈ 40 ms (release). The beam's 500 °C isotherm now reaches the bottom face
   at minute 14 (was 66); d500 at 120 min is 86.5 mm (was 29.9).
7. [x] **EC2 thermal properties + T_max per node** (`standards/ec2_2004.rs`).
   Density, specific heat with the moisture peak, lower-limit conductivity
   (EN 1992-1-2:2004 §3.3). Outside 20–1200 °C, hold the end value.
   Check: values at limits and breakpoints from the standard text; continuity
   where the standard is continuous; dt sensitivity across the moisture peak;
   Picard converges with variable properties; T_max never decreases.
   Done: `Thermal` trait (`k`, `rho`, `cp` at T, `is_constant`) implemented by
   `Material` and `standards::ec2_2004::Ec2Concrete { moisture, rho_20 }`.
   Capacity is the enthalpy secant (H tabulated every 1 °C, cell-midpoint rule: exact for the cp jump at 100 °C), so a
   node crossing the moisture peak takes its latent energy whatever dt is;
   conductivity is evaluated per element at the mean nodal temperature. Every
   Picard iteration rewrites all matrix values in place (same sparsity, symbolic
   analysis reused). `solve` returns `Solution { t, t_max }`. The §3.3.2(2) moisture
   branch applies to every u, u = 0 included (cp_peak = 900): cp is continuous in
   u and differs from the dry curve of §3.3.2(1) by at most 15 J/(kg·K) between
   100 and 200 °C.
   Measured: dt sensitivity (strip, ISO 834, h 25, ε 0.7, u = 3 %, 30 min, dt
   60/30/15 s): at 40 mm 141.19 / 140.37 / 139.93 °C (differences 0.82 and 0.44,
   ratio 1.85); at 20 mm 331.42 / 331.31 / 331.22 °C (0.11 and 0.084, ratio 1.34,
   thin peak layer not yet asymptotic). Wetter concrete: 331.3 °C (u = 3) vs
   356.4 °C (u = 0) at 20 mm. Picard: at most 8 iterations per step in the app
   case (was 5 with constant properties); wall time 0.71 s dev.
   Beam d500 (300×500, 3 faces, u = 1.5 %): 21.6 / 30.8 / 39.9 mm at 60 / 90 /
   120 min (constant properties: 36.8 / 58.9 / 86.5); surface reaches 500 °C at
   minute 12 (was 14).
8. [x] **EC2 Annex A validation** (slab + beam). Figure numbers, moisture and
   face conditions taken from the standard text, not from memory. Document
   source, digitization uncertainty, mesh, dt, measured error and refinement
   sensitivity in `docs/validation/`.
   Check: all compared points within ±5 % or ±25 °C (combination rule decided
   and recorded in this step); test bound ≈1.25× the measured error.
   Status (done): slab (54 points) max 9.7 °C, mean 2.9; beam (49 points,
   including the 3 R120 corner points) max 23.8 °C, mean 7.0; all within
   tolerance. Rule decided: |ΔT| ≤ max(5 %, 25 °C). The corner points had been
   assigned one isotherm too low (fixed after a 500 dpi visual re-check; see
   `docs/validation/ec2_annex_a/README.md`). Marginal: R120 side scan, worst
   +23.8 vs 25 limit.
   Note: corners need hx ≲ 6 mm for < 1 °C mesh asymmetry (single diagonal).

### D. Release

9. [x] **Native CLI** (`crates/cli`). Runs a rectangular section under ISO 834
   and exports temperatures over time as CSV.
   Check: reproduces the step 8 case; runs in CI.
   Status (done): `pyrosec` binary (clap); `RectSection` in core now shared by
   CLI, WASM and the Annex A tests. Integration tests run the real binary on the
   Annex A slab and beam: Annex A rule passes and CSV equals a core solve within
   0.001 °C. Slab re-measured with 2 mm lateral cells: max 9.7 °C, mean 2.9
   (unchanged); beam max 23.8 °C (unchanged). CI runs `pyrosec --help` as smoke.
   300x600 mm, 3 faces, 120 min: about 0.7 s in release.
10. [x] **Heat map polish.** Nonlinear solver in the web app, isotherms, legend,
    time slider, T–t chart at a clicked point (ECharts), full ES/EN texts,
    spalling warning.
    Check: heat map matches CLI output for the same case.
    Status (done): wasm frames equal a core solve on the same `RectSection` at
    every node and minute (< 1e-3 °C); `sampleT3` equals the CLI's interpolated
    points (< 2e-3 °C, 3-decimal CSV rounding); JS isotherms (100–1000 °C, port
    of `contour.rs`) equal the core 500 °C segments. Up to 3 pins (mouse or x/y
    form), collision-aware isotherm labels, spalling note citing EN 1992-1-2
    §4.5.1. ECharts loads lazily in its own chunk (510 kB, 172 kB gzip); the
    initial JS is 249 kB (79 kB gzip).
11. [x] **Release v0.1.0.** Hosting, deploy from CI, README with validation
    summary, PR `develop` → `main`, tag.
    Check: public URL works; CI green on `main`.
    Status (done): PR #2 merged; CI green on `main` (`check`, `web`, `deploy`).
    Live at https://daevid-noface.github.io/pyrosec/ (GitHub Pages; the `deploy`
    job publishes the tested `web/dist` on push to `main`). Tag `v0.1.0` and its
    GitHub Release, notes from `CHANGELOG.md`.

## Later milestones

- **M2:** section builder (parametric templates, live validation, automatic mesh)
- **M3:** steel reinforcement (500 °C isotherm, zone method) and the calc report
- **M4:** FRP and comparison
- **M5:** parametric fire (EN 1991-1-2 Annex A) with cooling
- **M6:** free polygon sections and didactic content

## Open questions

- Which FRP-at-temperature model to use (Bisby, Saafi or Nigro)
- When to add the general θ-method beyond default backward Euler
- Whether the Pyrosec domain and trademark are free
