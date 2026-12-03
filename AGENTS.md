# Pyrosec: guide for coding agents

This file is the single source of truth for every agent working in this repo
(Claude Code, Codex, OpenCode, …). `CLAUDE.md` only imports it. If you change
a rule, change it here.

Pyrosec is a free, open-source tool for the fire resistance of reinforced concrete
sections (steel and FRP). At its core is a transient thermal solver written in Rust.
It is the 2026 remake of SCBEAM, the author's 2021 thesis (Java/JavaFX).

**Where we are:** see [`docs/ROADMAP.md`](docs/ROADMAP.md). Read it first, and
update it when you finish a step.

## Local preferences

If an `AGENTS.local.md` file exists at the repo root, read it and follow it.
It holds the preferences of the person running you and is never committed
(`*.local.md` is git-ignored). Where it conflicts with this file, it wins.

## Agent rules

- **Language:** code, comments, commits and technical docs are in **English**.
- **Small steps.** Make one coherent change, verify it, summarize it, then stop.
- **Git actions need permission.** Do not commit, push, or open PRs unless you
  are asked to. **Never merge PRs**; maintainers merge them.
- **Verify, don't recall.** Before claiming a Rust or library API works, compile
  it. Report real command output. If a check fails, say so.
- **Don't reopen design decisions** (below) without the maintainer's agreement.

## Repo layout

```
Cargo.toml            workspace root (members = crates/*), resolver 3
crates/core/          pyrosec-core: solvers + standards (pure Rust, no I/O)
  src/lib.rs          module declarations only
  src/thermal1d.rs    1D transient conduction (M0)
  src/mesh.rs         structured T3 rectangle mesh
  src/material.rs     thermal material properties
  src/thermal2d.rs    2D transient FEM solver (conduction, fixed and convective faces)
  src/contour.rs      isotherm extraction (marching triangles)
  src/fire.rs         gas temperature curves (ISO 834, constant)
crates/wasm/          pyrosec-wasm: wasm-bindgen boundary for the web UI (`simulate`)
.github/workflows/    CI
docs/ROADMAP.md       milestones and current status
```

Planned crate: `crates/cli` (native CLI for validation runs). Create new crates with
`cargo new --lib --vcs none crates/<name> --name pyrosec-<name>`. Without
`--vcs none`, cargo creates a nested `.git`.

## Commands

Toolchain: Rust stable (edition 2024), via rustup.

```sh
cargo fmt --all                                  # format
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

**Definition of done:** all three pass locally. CI (`.github/workflows/ci.yml`)
runs the same three, with `RUSTFLAGS=-D warnings`, on pushes to `main`/`develop`
and on PRs.

## Git workflow

- `develop` is the working branch. `main` is stable and is the default branch.
- To release a milestone, open a PR from `develop` to `main`. CI must be green.
- Commits follow Conventional Commits: `feat`, `fix`, `test`, `docs`, `ci`,
  `chore`, `refactor`, with an optional scope such as `feat(core): …`.

## Code conventions

- **Units:** SI everywhere, temperatures in °C. Every physical field or
  parameter has a doc comment with its unit in brackets: `/// Thickness [m]`.
- **Docs:** `//!` at the top of each module, and `///` on every `pub` item.
- **Tests** live in the same file under `#[cfg(test)] mod tests`.
  - Compare floats with a tolerance (`(a - b).abs() < eps`), never with `==`,
    unless the value is exact by construction.
  - **Validation tests** compare against an analytical or published reference.
    Write the measured error in a comment and set the bound about 1.25× above
    the measured value, so regressions fail. Example:
    `matches_semi_infinite_erfc` measures 2.40 °C and asserts `< 3.0`.
  - For convergence tests, refine `dt ∝ dx²` with backward Euler, which is
    O(dt) + O(dx²), and expect an error ratio of about 4.
- **Dependencies:** add them only when there is a clear reason, and say why.
  Test-only crates go in `[dev-dependencies]`, for example `libm` for `erfc`,
  because `f64::erfc` is still unstable.
- If a function needs more than 7 parameters, clippy flags it. Group the inputs
  in a struct, as `Slab` does for the solver.
- Panic with a clear `assert!` on invalid input that would otherwise give silent
  garbage (example: `Slab::dx()` requires `nodes >= 2`).
- Keep `pyrosec-core` free of I/O and platform code, because it must compile
  to WASM.

## Design decisions (fixed)

- **Goal:** didactic but serious. Results are validated against public
  benchmarks and traceable to standard clauses. No certification.
- **Thermal solver:** transient 2D FEM on arbitrary sections. Linear triangles
  (T3) with lumped mass. Implicit time stepping (θ-method, backward Euler by
  default) with Picard/Newton iterations per step. 3D is only an animated
  extrusion of the 2D result.
  - Moisture is modelled with the EN 1992-1-2 §3.3.2 specific-heat peak.
    Conductivity uses the EC2 lower limit by default.
  - Exposed faces use h = 25 W/m²K (ISO 834), 50 W/m²K (hydrocarbon) or
    35 W/m²K (parametric fire). Unexposed faces use 4 W/m²K, or 9 W/m²K when
    radiation is included. Emissivity ε = 0.7.
  - Reinforcing bars are ignored thermally. T_max is stored per node, because
    cooling is irreversible for strength.
  - Spalling is not modelled; the UI only shows a warning.
  - The 1D solver in `thermal1d.rs` (M0) is finite differences with backward
    Euler and Thomas. On a uniform 1D grid that is identical to linear FEM with
    lumped mass.
- **Standards:** EN 1992-1-2:2004 and ACI 440.11-22 (FRP). Each standard is a
  data module, so EC2 2023 can be added later.
- **Stack:** Rust compiled to WASM and run in a Web Worker, plus a native CLI
  built from the same crate.
  - UI: React + Tailwind (Vite), Three.js (r3f), Konva, ECharts/Plotly and KaTeX.
  - Sparse linear algebra uses `faer`.
  - There is no backend. A project is a JSON file or URL.
- **v1 scope:** beams and slabs with steel (500 °C isotherm, zone method) and
  FRP, checked for bending and shear.
  - Fires: ISO 834, hydrocarbon, external, user CSV, and the EN 1991-1-2
    Annex A parametric fire with cooling. Exposure is set per face.
  - SuperTempCalc CSV import is kept.
- **Out of v1:** columns (v2), real 3D, localized fire and DXF.
- **Validation** uses public sources only:
  - analytical cases;
  - EC2 Annex A profiles, digitized, with a tolerance of ±5 % or ±25 °C;
  - published SAFIR/TASEF/Wickström cases;
  - thesis cases.
- **Legacy SCBEAM bugs:** each known bug becomes a test of the form "legacy
  gives X, the standard says Y, Pyrosec gives Y".
- **License:** AGPL-3.0-or-later.
  - The UI is in Spanish and English, with i18n from day 1.
  - Didactic content is written in Spanish first.
