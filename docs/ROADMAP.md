# Roadmap

Status of the project. Agents: read this file before starting, and update it
when a step finishes. Mark steps `[x]` and keep **Current step** accurate.

**Current step:** M5.12, release v0.6.0 (`PYRO-63`). Latest milestone release: M4 as [v0.4.0](https://github.com/Daevid-NoFace/calcina/releases/tag/v0.4.0).

## M0: Toolchain and 1D solver (done)

- [x] Cargo workspace and `calcina-core` crate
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
   wasm32-unknown-unknown -p calcina-core` passes and runs in CI.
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
   Status (done): `calcina` binary (clap); `RectSection` in core now shared by
   CLI, WASM and the Annex A tests. Integration tests run the real binary on the
   Annex A slab and beam: Annex A rule passes and CSV equals a core solve within
   0.001 °C. Slab re-measured with 2 mm lateral cells: max 9.7 °C, mean 2.9
   (unchanged); beam max 23.8 °C (unchanged). CI runs `calcina --help` as smoke.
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
    Live at https://daevid-noface.github.io/calcina/ (GitHub Pages; the `deploy`
    job publishes the tested `web/dist` on push to `main`). Tag `v0.1.0` and its
    GitHub Release, notes from `CHANGELOG.md`.

## M2: Section builder (done, v0.2.0)

Parametric orthogonal sections (rectangle, slab, T, I) with fire exposure per
polygon edge, an automatic mesh, the web on a general triangle mesh, and
projects as JSON or URL. Tasks are `PYRO-12` to `PYRO-21` (`M2.n` = `PYRO-(n+11)`).
Decided: no circle (columns are v2) and no hollow sections; clipped orthogonal
grid mesher (unstructured meshing waits for M6 free polygons); uniform
automatic cell size; SVG + form builder (no Konva until M6).

1. [x] **Name check → Calcina, UI font, logo.**
   Name check done 2026-12-07: "Pyrosec" clashes with Promat PYROSEC® fire-rated glass (EI 30–120, same sector); renamed to Calcina (free on crates.io and npm, no product found in fire/structural engineering). Pending: manual EUIPO/USPTO search for "Calcina".
   UI font: IBM Plex Sans (the only shortlisted family with basic Greek, ² and ≤/≥ on Google Fonts).
   Logo: "beam under slab with isotherm bands"; the light palette is one inferno step darker for contrast (`#d97706`, 3.19:1 on white).
   Files in `docs/brand/` and `web/public/`; shown in the app header and README.
2. [x] **Section model** (core). Orthogonal polygon with an `Exposure` per edge;
   templates rectangle, slab, T, I with default exposure; typed validation
   errors; replaces `RectSection`.
   Check: rectangle and Annex A results unchanged; degenerate T (flange = web)
   equals the rectangle.
   **Done:** `Section::new(Vec<Edge>)` (private field, so a `Section` is always
   valid), templates `rect`, `slab`, `tee`, `i_beam`, `SectionError` (9
   variants). `new` normalizes in a fixed order: finite check, drop zero-length
   edges, merge collinear same-exposure edges (also across the wrap), edge
   count, orthogonality, CCW orientation (exposure stays on its geometric
   edge), translation to the origin, canonical start (lowest y, then x),
   self-intersection, at least one fire edge. Degenerate T equals the rectangle
   once its adiabatic flange ends are set to fire; `i_beam` accepts
   hft + hfb = h within a 1e-9 relative tolerance (flanges stacked, no web).
   `mesh` returns `NotMeshableYet`
   for anything but a rectangle until M2.3; `interpolate` is rectangle-only until
   M2.6. Annex A summary and CLI CSVs unchanged.
3. [x] **Clipped-grid mesher.** Grid lines at every vertex coordinate,
   subdivided to ≈ 10 mm (at least 4 cells per thickness, node cap); keep
   interior cells, 2 T3 each; boundary edges tagged by polygon edge.
   Check: exact area and per-edge boundary length; conforming nodes; rectangle
   mesh unchanged.
   **Done:** `Mesh::orthogonal(outline, cell)`: grid lines at every vertex
   coordinate, each interval split in `max(N_MIN = 4, round(length / cell))`
   equal cells (rectangles too, so a very coarse cell now gives 4 cells); a
   cell is kept if its centre is inside (crossing number); nodes renumbered
   row-major, so a rectangle equals `Mesh::rectangle` exactly; boundary edges
   walk each polygon edge, so collinear edges with different exposure split at
   their shared vertex. `Section::mesh` no longer returns a `Result` and
   `SectionError::NotMeshableYet` is gone (8 variants). The node cap is deferred
   to M2.8 (`ponytail:` note in `orthogonal`); `cells` and `interpolate` stay
   rectangle-only until M2.6.
4. [x] **T/I validation.** Mesh convergence on a T beam (ratio ≈ 4); energy
   balance (boundary heat in = stored enthalpy, < 0.1 %); bounded search for a
   published T-beam case, digitized in `docs/validation/` if found.
   **Done:** energy balance (T 480×160×160×480 mm, EC2 concrete, 40 mm cells,
   dt 30 s, 60 min): boundary heat in 8.72510e7 J/m vs stored enthalpy 8.72507e7
   J/m, relative imbalance 3.3e-6 (bound 4.2e-6; ticket < 1e-3). Mesh convergence
   (`tests/tee_convergence.rs`; constant material, 30 min, 40/20/10 mm with
   dt ∝ cell²), away from the re-entrant corners (2c): e1 = 17.83 °C, e2 = 4.75
   °C, r = 3.76; in the corner zone r = 1.49 (singular corner, not asserted).
   Slow test (release, 20/10/5 mm): e1 = 4.75, e2 = 1.23, r = 3.87 away from
   corners; corner zone e1 = 10.72, e2 = 5.24, r = 2.05. Literature search found
   no usable published T/I case: `docs/validation/tee_search.md`.
5. [x] **Project JSON** (serde in core, no I/O) and CLI `--project`.
   Check: same JSON gives the same CSV in CLI and core; lossless round trip.
   **Done:** `project.rs`: `{version, section, exposure?, fire, duration_min}`,
   lengths in mm. `section` is a template (`rect`, `slab`, `tee`, `i_beam`)
   with its dimensions; `exposure` (optional, template defaults if omitted)
   lists one entry per raw template edge in `Template` vertex order, before
   normalization. `fire` is `"iso834"` only (M5 adds more). Strict reader:
   unknown fields are errors, `version` is read first (`UnsupportedVersion`).
   `serde_json` with `float_roundtrip` (default parsing can be 1 ULP off).
   Templates moved into `Template::edges()`; `Section` constructors unchanged.
   CLI `--project` excludes the geometry flags; `--cell/--every/--out` stay
   flags; `--points` needs a rectangle until M2.6; checks use the bounding box.
   Rect project rows equal the flags run; T rows equal an in-process core run;
   flag-path CSVs and Annex A unchanged. Example: `docs/examples/tee.json`.
6. [x] **WASM + web on a general mesh.** Nodes + triangles from WASM; raster,
   isotherms and pinned points per triangle (barycentric).
   Check: rectangle equals the M1.10 fixtures; a T equals core at every node.
   **Done:** core `Mesh::locate` (barycentric, linear scan, tolerance 1e-12,
   first match) and `Mesh::interpolate`/`eval` replace the rectangle-only
   `Section::interpolate`/`cells`; CLI `--points` works on any section and
   rejects points outside it. WASM `simulate(project_json)` returns `nodes`,
   `triangles`, `outline`, `frames`, `d500` (bbox 100–2000 mm stands in for the
   node cap until M2.8); the web builds a rect project from the form. Web:
   per-triangle `rasterize` (15 ms vs 43 ms for the old per-pixel sampler on
   the default beam), `locate`/`sampleAt` mirroring Rust, isotherms on any
   mesh, pins and T–t only inside the section; the map border is the section
   outline. Checks: M1.10 rectangle fixtures pass with the same tolerances and
   the raster equals the per-pixel sampler exactly; T fixture
   (`core_tee_60.json`): every point within 2e-3 °C of core (null in the void),
   500 °C isotherm equal to core within 1e-12; wasm T nodes/triangles equal
   `section.mesh`. No UI change for users until the builder (fire bars still
   come from the rectangle form).
7. [x] **Builder mockup** (canvas with 2-3 variants).
   **Done:** canvas https://claude.ai/artifact/KaCcUHK2LZMHUPH9j8Rfxc with three
   interactive variants: A (everything in the left panel), B (a "Section" tab
   with dimensions editable on the drawing), C (edges painted on the heat map).
   **Chosen: A with B's on-drawing dimensions.** The left panel holds the
   template chips, the scaled SVG with editable dimension inputs on the
   drawing, and below it a collapsed field grid kept in sync (keyboard and
   screen-reader fallback, `aria-describedby` errors); the map stays as is.
   Shared decisions: exposure is painted with a brush (Fire / Ambient /
   Adiabatic swatches, "apply to all", adiabatic drawn dashed, a list of real
   edge buttons); invalid input keeps the last valid drawing dimmed with a
   banner, offending fields in red; switching template (or a change in edge
   count) resets exposure to the template defaults with a notice; the slab is
   drawn as a wide segment with cut ends and a note on the 10 mm strip (1D);
   "Show mesh" toggle (off) with a node estimate.
8. [x] **Builder UI.** Template picker, dimensions, scaled SVG with clickable
   edges, live validation, optional mesh overlay, ES/EN.
   **Done:** WASM `inspect(project_json, with_mesh)` (main thread, < 1 ms):
   raw template outline and default exposure, node count, optional mesh,
   stable error codes with JSON params from exhaustive maps of
   `ProjectError`/`SectionError`. A 40 401-node cap (the old 2000×2000 worst
   case, ≈ 51 s native for 240 min) replaces the 100–2000 mm bbox limit, so the
   slab strip runs; a cheap bbox pre-check rejects absurd sizes before meshing.
   `simulate` returns per-edge exposure. Web: variant A panel (420 px) with
   dimension inputs on the drawing and a synced collapsible field grid, brush
   painting, edge list, "Show mesh", translated errors (calculation blocked
   while invalid, last valid drawing dimmed), results map with fire/adiabatic
   marks per edge from the result, slab shown as a wide 1D band, map sized to
   the card. Checks: 78 vitest tests incl. the TS outline/edge assumptions
   against the real wasm `inspect`; headless Chrome run of all four templates
   and an invalid T (blocked, translated banner), no console errors.
9. [x] **Save/open `.json` and shareable link** (`#p=…`).
   Check: lossless round trip; a web-saved JSON gives the same numbers in the
   CLI; a link reproduces the result.
   **Done:** Open / Save / Copy link next to the section title. Opening a file
   or link goes through wasm `inspect`: schema errors (json, version, exposure
   count, duration) are rejected with a translated message, geometry errors
   load into the builder to be fixed; only `JSON.parse` and the Rust reader
   touch the text. Link `#p=` = base64url(deflate-raw(json)) with the native
   `CompressionStream`, synced live with `replaceState` while valid, read on
   load and on `hashchange` (latest read wins; a rejected link stays in the
   address bar until the next edit); 64 kB caps on files, link text and
   decompressed output. Checks: vitest round trips for every template (default
   and painted exposure, decimals), share encode/decode incl. the 64 kB cap,
   the open filter against the real wasm, the web-saved
   `docs/examples/tee-web.json` byte-exact; CLI test: that file equals an
   in-process core run; headless Chrome: the link gives T max 942 °C at 60 min,
   the CLI 942.340 °C; a corrupt link shows the notice, no console errors.
10. [x] **Release v0.2.0.** README (templates, project JSON and link, T
    validation rows, screenshots of the builder and the results), CHANGELOG,
    versions 0.2.0 in the crates and `web/package.json`, PR `develop` → `main`,
    tag `v0.2.0` and its GitHub Release (notes from `CHANGELOG.md`).
    Check: CI green on `main`; the public app shows the builder and computes a T.
    Patch v0.2.1 (2026-12-11): the map card no longer stretches to the builder
    height (blank gap under the map); README screenshot retaken.

## M3: Steel and calc report (done, v0.3.0)

Fire resistance of steel-reinforced beams and slabs on the M2 sections, with a
traceable calculation report. Tasks are `PYRO-22` to `PYRO-34`
(`M3.n` = `PYRO-(n+21)`). Decided in the planning session of 2026-12-12:

- **Checks:** bending M_Rd,fi by the 500 °C isotherm method (EN 1992-1-2
  Annex B.1, main) and the zone method (Annex B.2, for comparison), sagging and
  hogging; shear V_Rd,fi by Annex D. Out: tabulated data as a method, columns
  and buckling (v2), torsion.
- **Reinforcement:** longitudinal rows per face (`bottom`/`top`: n, Ø [mm],
  axis distance a [mm]), several rows per face, bars spread evenly over the
  useful width (web for bottom rows of T/I, flange for top rows) with the same
  a to the sides (a_sd); stirrups (Ø, spacing s, legs, cover). Free bars (x, y)
  wait for M6. Bar temperature = concrete temperature interpolated at the bar
  centre (`Mesh::interpolate`; bars stay thermally ignored).
- **Materials:** f_ck C20/25..C50/60 (high-strength concrete, Section 6, is
  out), siliceous (default) or calcareous aggregate (k_c, Table 3.1); f_yk
  (default 500 MPa), hot-rolled (default) or cold-worked. Steel reduction,
  class N (Table 3.2a / Fig. 4.2a): curve 1 or 2 for tension bars
  (ε_s,fi ≥ 2 %), curve 3 for compression bars and stirrups. γ_M,fi = 1.0,
  α_cc = 1.0. Every factor carries its clause reference. Class X is a later
  `standards` option.
- **Actions and failure time:** M_Ed,fi [kN·m] (sign: positive = bottom in
  tension) and V_Ed,fi [kN], entered directly (optional η_fi helper in the UI
  only). R_d,fi(t) per minute for each method; t_fail = first minute with
  R < E, interpolated; R class (30/60/90/120/180/240) ≤ t_fail and ≤ duration,
  "≥ duration" if no failure; utilization E/R at the slider minute. Without
  actions, only the resistance curves.
- **Numerics:**
  - 500 °C method: clip each T3 at the 500 °C isoline (linear in a T3, same
    interpolation as `contour.rs`); rectangular block λ = 0.8, η = 1
    (EN 1992-1-1 §3.1.7), f_cd,fi = f_ck; strain compatibility with
    ε_cu = 3.5 ‰, elastic-perfectly plastic steel (k_s·f_yk, k_Es·E_s);
    neutral axis depth by bisection on ΣF = 0.
  - Zone method generalized: sample ten equal zones along the normal from
    each exposed edge's midpoint. Use the first continuous thickness or half
    of it if the opposite face is exposed. Apply each edge's own setback
    from (B.11/B.12) and use the smallest reference k_c(θ_M) for the retained
    concrete. At re-entrant corners, one midpoint profile does not represent
    thermal variation along the edge.
  - Shear (Annex D): evaluate curve 3 at the temperature of point P on each
    stirrup leg, where it crosses the boundary of the effective tension area
    facing the neutral axis (EN 1992-1-2:2004 D.3(4)–(5), Figure D.2;
    EN 1992-1-1:2004 §7.3.2). Apply EN 1992-1-1 §6.2 to the 500 °C reduced
    section. Set the compression strut angle in `reinforcement.stirrups.theta_deg`
    (default 45°), with the recommended limits 1 ≤ cot θ ≤ 2.5 (6.7N).
    Without stirrups, use V_Rd,c. With stirrups, use min(V_Rd,s, V_Rd,max)
    and report all three values in the trace. Use z = 0.9d for both V_Rd,s
    and V_Rd,max, with d measured from the reduced compression face at each
    minute to the area centroid of bars with tensile strain in the bending
    equilibrium (EN 1992-1-1:2004 §6.2.3(1), no axial force).
    V_Rd,c neither adds to nor sets a lower bound on the reinforced resistance.
    Space vertical legs uniformly across the original web, with outer axes
    at clear cover + half the stirrup diameter from each side. Sum the leg
    contributions to V_Rd,s = (z cot θ / s) Σᵢ A_sw,i k_s(T_P,i) f_yk.
    Trace each leg's P coordinates, temperature, curve 3 factor and contribution.
    Positive M_Ed,fi puts the bottom in tension and negative M_Ed,fi puts
    the top in tension. For zero or missing M_Ed,fi, evaluate both directions
    at each minute. If both are valid, use the lower shear resistance and
    trace the governing direction.
    If either is indeterminate, the overall resistance is indeterminate.
    Keep both directional results in the trace, including any valid value.
    For each direction and minute with stirrups, locate P using the reduced
    section depth h, effective depth d and corresponding neutral axis depth x.
    Measure h_c,eff = min(2.5(h − d), (h − x)/3, h/2) from the reduced tension
    face. If h − d < 0, report that direction as indeterminate in the trace.
    For rectangular, T and I sections, use the minimum residual width in the
    tension zone for V_Rd,c and the minimum residual web width between the
    compression and tension chords for V_Rd,max. For slabs with adiabatic
    sides, use a 1 m reference width for both checks.
    Include the extreme tension fibre even when it tapers to a point. A zero
    tension-zone width gives a known V_Rd,c of zero. Trace the reason and
    skip the reinforcement ratio to avoid dividing by zero.
    For A_sl, assume that longitudinal tension bars extend at least l_bd + d
    beyond the section (EN 1992-1-1:2004 §6.2.2, Figure 6.3). State in the
    trace that sufficient anchorage is assumed and has not been verified.
- **Validation:** (1) analytical: a uniform 20 °C field gives the cold
  EN 1992-1-1 result (1e-6), an imposed field gives a hand-calculated reduced
  section; (2) bounded search for a published worked example (Designers'
  Guide to EN 1992-1-2, The Concrete Centre, fib Bulletin 46), digitized in
  `docs/validation/` if found, recorded otherwise; (3) Table 5.5 coherence:
  simply supported beams with 5Ø12, 7Ø12 and 9Ø12 respectively at the
  column 5 (b_min, a) pairs for R60/R90/R120 loaded at
  η_fi = 0.7 of the cold M_Rd give t_fail ≥ R (margin recorded); (4) zone vs
  500 °C method on the Annex A rectangle, difference bounded at ~1.25× the
  measured value. Legacy SCBEAM bugs are FRP and go to M4.
- **Calc report:** the core returns a structured trace (steps
  `{clause, quantity, value, unit, inputs}` with neutral keys such as
  `ec2_1_2.table_3_2a.ks`), no prose; the web renders it as a "Report" view
  with print CSS (browser "Save as PDF"), KaTeX formulas, ES/EN (Spanish
  first). Contents: inputs; thermal assumptions and their validation; bar and
  stirrup temperatures at t; reduced-section figures (SVG); step-by-step
  equilibrium with formula, values and clause; utilization, t_fail, R class,
  R(t) chart; warnings (spalling, zone-method corners, not certified). No PDF
  library.
- **Project and architecture:** project JSON v2 adds optional
  `reinforcement`, `materials` and `actions` (v1 still reads, as v2 without
  reinforcement; the web saves v2; `deny_unknown_fields` kept). Core module
  `mechanics/` with pure functions (mesh + frame temperatures + reinforcement
  + materials → result + trace); material laws in `standards/ec2_2004.rs`.
  New wasm `check(project_json)` reuses the worker's cached thermal result:
  changing reinforcement, materials or actions does not re-run the thermal
  solve (only section, exposure, fire or duration do). The worker keeps
  f64 frames and sends f32 display copies. Request traces separately with
  `trace(project_json, minute)`. CLI: `--check mechanical.csv` writes a
  separate minute history. `--trace out.json` selects the last minute
  unless `--trace-minute N` is given.

1. [x] **Material laws.** k_s (curves 1, 2, 3), k_Es, k_c (siliceous,
   calcareous) in `standards/ec2_2004.rs`; tests against Tables 3.1 and 3.2a.
   The modulus factors use Table 3.2a columns 6 and 7 in the edition
   incorporating the July 2008 corrigendum. Curve 3 follows §4.2.4.3(1)
   and Figure 4.2a. Tests cover every tabulated point for the implemented
   factors, intermediate values, and the 20–1200 °C endpoint policy.
2. [x] **Project v2.** `reinforcement`, `materials`, `actions`; bar placement
   from rows; validation (bars inside the section, minimum spacing); v1 and v2
   read; CLI reads v2.
   The web saves v2 and preserves mechanical fields when editing a project's
   thermal inputs. Longitudinal spacing follows EN 1992-1-1:2004 §8.2 with
   configurable maximum aggregate size (20 mm by default). Slab bar placement
   uses a 1 m mechanical width and samples the centre of the thermal strip.
   CLI regression tests compare v1 and reinforced v2 thermal CSV data and
   confirm rejection of insufficient clear spacing.
3. [x] **Equilibrium engine.** Mesh clipping by isoline or set-back, area and
   moment integrals; neutral axis by bisection with strain compatibility;
   analytical tests (20 °C = cold, imposed field = hand calculation).
   The gross compression block integrates every retained fragment within its
   depth. Setback bands stop at edge endpoints and overlaps are removed once.
   The solver keeps all bars at their original coordinates, with fixed steel
   properties during each search. It returns signed bending moment, concrete
   and bar results, or distinct errors for empty concrete and a missing
   equilibrium bracket. Maximum relative errors against hand calculations
   were 1.24e-9 in neutral axis depth and 1.63e-9 in moment (limit 1e-6).
   Maximum normalized force residual was 6.99e-10 (limit 1e-9). The doubly
   reinforced benchmark also checks that the compression bar remains elastic.
4. [x] **Bending, 500 °C method.** Sagging and hogging, trace,
   M_Rd,fi(t), t_fail, R class.
   The core evaluates both directions per minute and builds a clause-linked
   trace for a requested frame. The concrete cut retains T ≤ 500 °C. Steel
   curve selection starts at curve 3, allows one round of promotions and
   rechecks the tensile strain after every recalculation. The concrete block
   stress is reduced by 10% when the compression zone narrows at its extreme
   fibre. Once triggered, the factor stays fixed for that frame and direction.
   Adiabatic slab sides are required for per-metre resistance and the concrete
   cut projects the slab strip's centreline temperatures across that width.
   Empty concrete contributes zero resistance. Unresolved points interrupt
   failure interpolation and preserve only the class demonstrated before
   the gap. Table B.1 caps the reported flexural class (R60–R240) using the
   original rectangle width, the web width for T/I or 1 m for slabs. The
   30-minute threshold is a separate numerical check. A zero moment demand
   leaves both curves available without a failure time or class.
   Imposed thermal fields match hand moments within 7.46e-11 relative error
   (limit 1e-6). End-to-end tests use simulated thermal fields for the Annex A
   beam geometry, a T section and an adiabatic slab. See step 7 for the
   published resistance comparison.
5. [x] **Bending, zone method (generalized).** Trace; cross-check against the
   500 °C method.
   The trace distinguishes the one-sided equivalent-wall calculation from
   independent edge profiles, reports the governing edge and records vertex
   ties, undefined setbacks and setbacks clamped to zero. A uniform 20 °C
   field retains the full section. Zero reference strength gives a known zero
   resistance. Steel and the narrowing correction use the shared bending
   calculation. Both directions, first failure and numerical flexural duration
   thresholds are available per project. The Table B.1 class cap stays with
   the isotherm method.
   One-sided slab hand comparison: 9.89e-11 relative moment error (limit 1e-6).
   Annex A beam, all minutes from 0 to 120 and both directions: maximum
   difference was 17.014607% of the cold resistance in that direction, at
   minute 120 in hogging. Regression limit: 21.27% (about 1.25 times measured).
6. [x] **Shear, Annex D.** V_Rd,fi(t) and trace (`PYRO-27`).
   `mechanics::shear::Shear` evaluates minute frames, interpolates the first
   failure against positive V_Ed,fi and stops the check at unresolved samples.
   The hand check for a 300 × 500 mm beam with d = 460 mm and two Ø8 legs
   at 150 mm gives 138.733 kN at 20 °C and 117.923 kN with P temperatures
   of 100 and 400 °C. Peak relative error including interpolation was
   2.67e-15 (limit 3.4e-15). Thermal integration tests cover 60 minutes
   for the Annex A beam geometry and a T section.
7. [x] **Validation** (`PYRO-28`). The Ø12 cases meet R60/R90/R120 on both
   meshes, with refined margins of +2.31, +12.74 and +51.98 min. The original
   Ø16 regressions retain the R60 and R90 shortfalls. The JRC mid-span
   comparison gives 45.967 vs 46 kN·m at 120 min with prescribed bar
   temperatures. See the [validation report](validation/ec2_mechanical/README.md).
8. [x] **WASM and CLI** (`PYRO-29`). Mechanical edits reuse one thermal solve
   in the WASM cache test. CLI checks consume each minute during the thermal
   solve, independently of thermal CSV sampling. Integration tests compare
   curves and selected traces against core results and verify byte-identical
   thermal CSV output.
9. [x] **Mockups** (`PYRO-30`). The [interactive canvas](https://github.com/Daevid-NoFace/calcina/blob/v0.4.2/docs/mockups/m3.html)
   compares A (integrated panels), B (workspaces) and C (three-column studio).
   Open the HTML file locally. It uses precomputed results for the
   [reinforced beam](examples/reinforced.json). Input edits are illustrative.
   **Chosen: B.** Four workspaces share one project and the selected minute.
   - **Modeling:** edit reinforcement in a table and on the section drawing.
     Selecting a bar selects its row and vice versa. Edit the axis distance
     on the drawing and validate spacing as rows change. M3 places bars
     automatically within each row. Include stirrups, materials and actions.
   - **Thermal analysis:** the map sets the minute for bar temperatures,
     both resistance charts and the report.
   - **Resistance:** show bending and shear together on desktop and in tabs
     on mobile. Align the time axes and keep separate units. Compare demand
     with both bending methods and Annex D shear. Show utilization, failure
     time and the R class for the 500 °C bending method.
   - **Report:** start with an executive summary. Let users select technical
     appendices for printing, including the full calculation at the selected
     minute via `trace()`.
10. [x] **Web: reinforcement editor** (`PYRO-31`). Modeling and thermal
    analysis share a v2 project. New projects and v1 imports start without
    reinforcement. The optional example tries layouts against the Rust
    validator. The η_fi helper saves only the applied fire actions.
    Incompatible layouts remain editable and can be reopened as drafts.
    They block sharing and mechanical checks while valid thermal inputs
    remain usable. Mechanical edits do not queue another thermal solve.
    The drawing and heat map use bar centres from WASM. Slabs display
    bars across 1 m and sample the thermal strip centre at each row depth.
    Six tracking slots are shared by fixed points and bars, oldest out first.
    Bar tracking follows the exact relative position within the same row
    and ends when the position disappears.
11. [x] **Web: mechanical results** (`PYRO-32`). Resistance requests
    `check()` on entry and reuses the result for an unchanged project.
    Charts share the map minute. The bending direction selector affects
    only the curves. Independent overlays show the 500 °C isotherm by
    default and the zone boundary from the core's per-edge setbacks.
    The summary compares first failure and current utilization separately
    across B.1 bending and shear. B.2 remains a numerical comparison.
    Missing samples break the curves and preserve only proven results.
    Without actions, only resistance curves are shown. Vitest checks both
    moment signs against real WASM results at every minute.
12. [x] **Web: calc report.** PYRO-33. The progressive ES/EN report keeps
    valid thermal results when mechanical checks are unavailable. It includes
    an executive summary, resistance histories and six independent annexes.
    Worked calculations use KaTeX and the selected minute's WASM trace.
    The A4 preview and browser print output share numbered portrait sheets.
    Tests cover both languages for solver quantities. Headless Chromium PDF
    checks covered thermal-only, full, long-table and invalid-layout cases.
13. [x] **[Release v0.3.0](https://github.com/Daevid-NoFace/calcina/releases/tag/v0.3.0).**
    Published the [120-minute beam](examples/reinforced-120.json) and its
    [English calculation report](https://github.com/Daevid-NoFace/calcina/releases/download/v0.3.0/reinforced-120.pdf).

## M4: FRP and comparison (done)

Fire resistance of beams and slabs reinforced with GFRP bars, alone or mixed
with steel, plus comparison of variants, FRP models and parameter sweeps.
Tasks are `PYRO-35` to `PYRO-51` (`M4.n` = `PYRO-(n+34)`). Decided in the
planning session of 2026-12-18:

- **Cold base:** ACI 440.11-22 (GFRP only) for flexure and shear, applied to
  the EC2 500 °C reduced section from M3. Whitney block (β1 by f'c,
  ε_cu = 0.003), φ = 1.0 in the fire situation, FRP in compression ignored.
  Every factor carries its clause key (`aci_440_11.*`). The maintainer
  provided Chapter 22 in SI and approved the published ACI text and
  SI appendix for its cross-references. Verify each clause before coding.
- **FRP temperature models:** normalize Bisby's sigmoid fits for strength
  and modulus separately at 20 °C (default). Use Saafi (2002) with the
  thesis Tables 4–5 cold endpoint for comparisons and legacy tests.
- **Reinforcement:** material per bar row (`steel` or `gfrp`), so hybrid
  sections are allowed. GFRP rows carry f_fu, E_f, optional T_g and the model. GFRP
  stirrups with the bend-strength reduction of ACI 440.11-22. Bar and stirrup
  temperatures as in M3 (interpolated at the centre or at point P).
- **Anchorage / T_g:** warn independently when either GFRP end reaches
  T_g. Missing end temperatures leave the check unevaluated unless a
  crossing is known. Steel keeps the M3 anchorage assumption.
- **Fire:** ASTM E119 standard curve for the thesis comparison.
- **Comparison:** (a) A/B variants of one project with overlaid R(t) and a
  difference table; (b) the same project under each FRP model;
  (c) sensitivity sweep of one mechanical parameter (axis distance, Ø, bar
  count, f_ck, f_fu) → t_fail vs parameter. Sweeps of mechanical parameters
  reuse the cached thermal solve; thermal parameters (section, fire) wait.
- **Project:** JSON v3 (v1 and v2 still read). `deny_unknown_fields` kept.
- **Legacy SCBEAM bugs:** each of the 7 known calculation bugs becomes a
  "legacy gives X, the standard says Y, Calcina gives Y" test, or the README
  records why it does not apply.

1. [x] **[Sources](validation/frp/README.md)** (`PYRO-35`). Verified ACI
   440.11-22 Chapter 22 (SI), listed missing clauses, cross-checked the
   material fits and E119 temperatures, and separated the thesis cases
   from the published furnace tests.
2. [x] **FRP material laws** (`PYRO-36`). `standards/frp.rs` provides
   k_f(T) and k_E(T). Tests cover the raw and normalized Bisby curves,
   both thesis tables and the Saafi strength jump just above 20 °C.
3. [x] **ASTM E119 fire** (`PYRO-37`). Checked all 61 tabulated points,
   linear interpolation and the 8 h plateau. ISO 834 stayed byte-identical
   on the Annex A beam (all 240 steps, nodal maxima and minute CSV).
   Files v1 and v2 remain ISO-only.
4. [x] **[Project v3](examples/hybrid-astm.json)** (`PYRO-38`). Explicit steel
   or GFRP per row and stirrup. The CLI reads v1–v3 and solves ISO 834 or
   ASTM E119. V2 steel CSV and trace survive migration byte for byte.
   The editor stays on v1/v2 until it can preserve v3 inputs.
5. [x] **Elastic-brittle bars in the equilibrium engine** (`PYRO-39`).
   `solve_with_laws` checks concrete crushing, first GFRP rupture and
   simultaneous failure with a strain-dependent equivalent block.
   [Hand checks](validation/frp/README.md#hand-checks) cover both bending
   signs, a change in governing layer and steel outside the retained face.
   Peak relative depth and moment errors were 7.451e-10. The reference
   parabola is confined to tests. The production law belongs to PYRO-40.
6. [x] **[Flexure on the reduced section](validation/frp/README.md#flexure-on-the-reduced-section)**
   (`PYRO-40`). The Rust core computes signed nominal moment histories,
   first failure and traces for longitudinal GFRP and hybrid layouts.
   The cold Whitney check matched the analytical solution within 1.31e-9
   relative error (target 1e-6). At earlier rupture Calcina normalizes a
   parabola-rectangle block to Whitney and reports the R22.3.1.1 comparison
   separately for intact, singly reinforced rectangles.
7. [x] **[One-way shear on the reduced section](validation/frp/README.md#one-way-shear-on-the-reduced-section)**
   (`PYRO-41`). The Rust core solves cracked elastic equilibrium for V_c
   and samples each GFRP or steel leg at P. GFRP stirrups require the design
   bend strength `f_fb_mpa` for shear. Hand checks gave 131.429 kN at 20 °C,
   88.108 kN with imposed temperatures and 188.619 kN with steel stirrups
   in the same hot field.
8. [x] **[Anchorage / T_g check](validation/frp/README.md#anchorage-temperature--pyro-42)**
   (`PYRO-42`). Independent end fields on the section mesh track the
   hottest bar in each longitudinal GFRP row. The first observed reach
   survives cooling and missing samples. Imposed fields and a hot ASTM
   E119 span with cool ends confirm the warning is separate from flexure
   and shear.
9. [x] **[SCBEAM regressions](validation/frp/README.md#scbeam-regressions)**
   (`PYRO-43`). Nine Rust tests cover all seven entries in SCBEAM's
   `CLAUDE.md`. The reference notes record Java outputs at `662eca5`,
   independent checks and differences between the two design methods.
10. [x] **[Validation](validation/frp/README.md#beam-comparisons)** (`PYRO-44`).
    Calcina gives 123.92 kN·m vs 125.6 and 129.5 for the thesis beam at
    70 min under ASTM E119. All 12 shear results exceed Table 18's Saafi column.
    Separate checks compare 18 temperatures from two Abbasi and Hogg
    furnace tests. The 70 min reference remains a prediction.
11. [x] **[Comparison core](validation/frp/README.md#mechanical-comparisons)**
    (`PYRO-45`). A/B curves, signed differences and Bisby vs Saafi reuse
    one thermal history. All five mechanical sweeps match standalone
    flexure and shear times on the 61-frame ASTM E119 hybrid example.
12. [x] **[WASM and CLI](reference.md#mechanical-results)** (`PYRO-46`).
    Shared JSON exposes GFRP checks, independent end fields, traces and
    comparisons. Tests compare both interfaces with the core and check
    the compiled WASM against native hybrid beam results. Steel keeps its
    CSV and JSON formats. The editor still protects v3 files.
13. [x] **[Mockups](https://github.com/Daevid-NoFace/calcina/blob/v0.4.2/docs/design/m4-13/README.md)** (`PYRO-47`). The maintainer
    selected C for both workspaces. Edit reinforcement on the section and
    compare equal-scale details in a dedicated workspace. Desktop, tablet
    and phone frames cover variants, models, sweeps and partial results.
14. [x] **Web: FRP reinforcement editor** (`PYRO-48`). Edit materials by row
    and stirrup, save v3 projects and inspect partial ACI results. Imported
    anchorage histories stay in the session and clear on thermal changes.
15. [x] **[Web: comparison workspace](reference.md#mechanical-comparisons)** (`PYRO-49`).
    Compare compatible projects or Bisby and Saafi on one thermal history.
    Resume parameter sweeps, promote a sample to B and export v3 projects,
    CSV tables and PNG or SVG plots.
16. [x] **[Web: report](reference.md#reproducible-reports)** (`PYRO-50`).
    GFRP trace, anchorage temperature warnings and optional comparison annex.
    Restore reproducibility archives and compare recalculated results.
17. [x] **[Release v0.4.0](https://github.com/Daevid-NoFace/calcina/releases/tag/v0.4.0)** (`PYRO-51`).

## M5: Parametric fire with cooling

EN 1991-1-2 Annex A gas curve and section checks through the whole fire,
decay phase included (EN 1992-1-2 §2.1.3). Tasks are `PYRO-52` to `PYRO-63`
(`M5.n` = `PYRO-(n+51)`). Decided in the planning session of 2026-12-29:

- **Scope:** parametric fire only, with steel, GFRP and hybrid sections.
- **Inputs:** O, b, q_t,d and growth rate, within the Annex A limits.
  No compartment calculator.
- **Thermal properties on cooling:** irreversible. Conductivity and density stay
  at their values for T_max and the moisture peak is spent once.
- **Strength on cooling:** concrete and GFRP use T_max. Hot-rolled steel uses
  the current temperature and cold-worked steel uses T_max. One shared
  function computes the running maximum for the CLI and WASM.
- **Methods:** the zone method gives no result under a parametric fire
  (§4.2.1). The 500 °C isotherm checks Table B.1(b) and O ≥ 0.14 m^½.
  Outside those limits the value is numerical, with a warning. No R class.
- **Duration:** up to 480 min under a parametric fire, within the current
  memory limit. If resistance can still fall at the end, the verdict is
  "fire not completed", never "survived".
- **Project:** JSON v4 (v1 to v3 still read).
- **Regression:** ISO 834 and ASTM E119 results stay identical, except for
  the project file version.

1. [x] **[Sources](validation/parametric_fire/README.md)** (`PYRO-52`).
   Annex A equations read from the standard and cross-checked against three
   published curves. Two computed benchmarks with cooling found. Corrigendum
   AC:2013 leaves the equations unchanged.
2. [x] **Parametric gas curve** (`PYRO-53`). `fire.rs`, with h = 35 W/m²K tied
   to the fire. Check: SX042a, continuity at the peak, both regimes.
3. [x] **[Thermal solver on cooling](thermal-solver.md#parametric-fire-and-cooling)**
   (`PYRO-54`). SX042a and fast cooling (140 °C/min) checked at 30, 15 and
   7.5 s. Maximum final relative energy imbalance 1.67 × 10⁻⁵. Mean temperature
   differences fell by factors of 2.02 and 2.11 under time refinement.
4. [x] **[Project v4](reference.md#project-files)** (`PYRO-55`). The core
   upgrades v1–v3 and validates the [parametric inputs](examples/parametric-sx042a.json)
   in v4.
5. [x] **[Mechanics with T and T_max](validation/parametric_fire/README.md#strength-on-cooling)**
   (`PYRO-56`). Flexure, shear and GFRP checked against hand calculations on
   imposed fields. A solved SX042a beam loses concrete for good, and only
   hot-rolled steel recovers. The T_g warning needed no change. The outputs
   of four ISO 834 and E119 CLI runs stayed byte-identical. The zone method
   refuses parametric fires.
6. [x] **[Full-fire verdict](validation/parametric_fire/README.md#full-fire-verdict)**
   (`PYRO-57`). First crossing during heating or cooling, or survival only
   after the gas returns to 20 °C and all nodes fall below 25 °C. Otherwise
   the fire is incomplete. Table B.1(b) rounds loads up. No R class or
   numerical threshold. All four outcomes checked on a solved beam.
7. [x] **[CLI and WASM](reference.md#thermal-trace)** (`PYRO-58`). Shared
   Annex A trace, exposure coefficient and minute histories. Parametric
   steel checks omit zone values and explain why. Up to 480 min within
   the WASM frame budget. CLI and WASM checked against the core and each other.
8. [x] **[Cooling benchmarks](validation/parametric_fire/README.md#cooling-benchmarks)**
   (`PYRO-59`). Compared 105 SAFIR readings with both concrete configurations.
   The 180 min fire has an unresolved 208 °C corner discrepancy after
   refinement. ACI slab sensitivity is exploratory because inputs are incomplete.
9. [x] **Mockups** (`PYRO-60`). Selected B with C's clickable milestones.
   The [fire tab](design/m5-9/fire.png) previews the gas curve.
   The [thermal map](design/m5-9/damage.png) has separate toggles for
   accumulated damage, its outline and the current 500 °C isotherm.
   The [verdict](design/m5-9/verdict.png) keeps the first failure visible
   above aligned gas and resistance curves. All views share the selected
   minute. For events between samples, show the event time and select
   the first sample after it.
10. [x] **Web: editor, map and resistance** (`PYRO-61`). Shared minute and
    event navigation, independent damage and isotherm layers, full-fire verdict
    and aligned curves. All 241 samples of gas temperature, both bending
    directions and shear match the CLI for the example beam within roundoff.
11. [x] **Web: report and help** (`PYRO-62`). The summary retains the cycle
    verdict. Annex A reproduces both gas regimes from WASM. The report
    distinguishes current and governing reinforcement temperatures. Updated
    ES/EN help, README, reference and thermal solver notes.
12. [ ] **Release v0.6.0** (`PYRO-63`).

## Later milestones

- **M6:** free polygon sections and didactic content

## Open questions

- Hydrocarbon, external and user-CSV fires and SuperTempCalc CSV import are
  v1 scope but not assigned to a milestone yet
- When to add the general θ-method beyond default backward Euler
- Published T/I temperature benchmark (Wickström 2016, EN 1992-1-2:2023): see `docs/validation/tee_search.md`
- Trademark check for "Calcina": no identical mark at EUIPO, USPTO or among OEPM
  national marks (2026-12-23). The closest is EUTM 018457668 CALCINI, class 9,
  for computer hardware. Pending: TMview for other national offices,
  international marks and similar names at USPTO
