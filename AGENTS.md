# Calcina: guide for coding agents

This file is the single source of truth for every agent working in this repo
(Claude Code, Codex, OpenCode, …). `CLAUDE.md` only imports it. If you change
a rule, change it here.

Calcina is a free, open-source tool for the fire resistance of reinforced concrete
sections (steel and FRP). At its core is a transient thermal solver written in Rust.
It is the 2026 remake of SCBEAM, the author's 2021 thesis (Java/JavaFX).

**Roadmap:** consult [`docs/ROADMAP.md`](docs/ROADMAP.md) when a task affects
project scope or a milestone. Update the roadmap only if the task changes a
milestone's status.

## Local preferences

If an `AGENTS.local.md` file exists at the repo root, read it and follow it.
It holds the preferences of the person running you and is never committed
(`*.local.md` is git-ignored). Where it conflicts with this file, it wins.

## Agent rules

- **Language:** code, comments, commits and technical docs are in **English**.
- **Small steps.** Work in small, coherent steps. Verify each step and continue
  until you meet the task's objective.
- **Git actions need permission.** Do not commit, push, or open PRs unless you
  are asked to. **Never merge PRs**; maintainers merge them.
- **Verify, don't recall.** Before claiming a Rust or library API works, compile
  it. Report real command output. If a check fails, say so.
- **Don't reopen design decisions** (below) without the maintainer's agreement.

## Repo layout

- `crates/core/` contains the solvers and standards in platform-independent Rust
  without I/O.
- `crates/cli/` provides the native `calcina` command and CSV output.
- `crates/wasm/` exposes the Rust solver to the web app through wasm-bindgen.
- `web/` contains the React and TypeScript app, built with Vite. It runs the WASM
  solver in a Web Worker.

Use the codebase knowledge graph to locate specific modules.

Create new crates with
`cargo new --lib --vcs none crates/<name> --name calcina-<name>`. Without
`--vcs none`, cargo creates a nested `.git`.

## Commands

Toolchain: Rust stable (edition 2024), via rustup.

```sh
cargo fmt --all                                  # format
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Native CLI (lengths in mm, CSV out; see `--help`):

```sh
cargo run --release -p calcina-cli -- --b 300 --h 600 --fire bottom,left,right --minutes 120 --out beam.csv
cargo run --release -p calcina-cli -- --project docs/examples/tee.json --out tee.csv
```

Web app (from `web/`, Node 24 + pnpm, `wasm-bindgen-cli` =0.2.130):

```sh
pnpm dev      # builds the wasm, then Vite dev server
pnpm build    # wasm + tsc -b + vite build (base /calcina/, for GitHub Pages)
pnpm test     # vitest
```

**Before opening a PR:** run only the local checks relevant to the change.
GitHub Actions runs the full PR check suite defined in
[`.github/workflows/ci.yml`](.github/workflows/ci.yml).

## Git workflow

- `develop` is the working branch. `main` is stable and is the default branch.
- To release a milestone, open a PR from `develop` to `main`. CI must be green.
- A push to `main` deploys the web app (`web/dist`) to GitHub Pages from CI.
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
  - Validation against published references that need several modules (mesh +
    material + solver) lives in `crates/core/tests/` as integration tests, with
    the digitized data and a README in `docs/validation/<case>/`.
  - **EC2 Annex A rule:** every compared point must satisfy
    |T_solver − T_ref| ≤ max(5 % of T_ref, 25 °C); the test also bounds the
    maximum error at about 1.25× the measured value.
  - For convergence tests, refine `dt ∝ dx²` with backward Euler, which is
    O(dt) + O(dx²), and expect an error ratio of about 4.
- **Dependencies:** add them only when there is a clear reason, and say why.
  Test-only crates go in `[dev-dependencies]`, for example `libm` for `erfc`,
  because `f64::erfc` is still unstable.
- If a function needs more than 7 parameters, clippy flags it. Group the inputs
  in a struct, as `Slab` does for the solver.
- Panic with a clear `assert!` on invalid input that would otherwise give silent
  garbage (example: `Slab::dx()` requires `nodes >= 2`).
- Keep `calcina-core` free of I/O and platform code, because it must compile
  to WASM.

## Design decisions (fixed)

- **Goal:** didactic but serious. Results are validated against public
  benchmarks and traceable to standard clauses. No certification.
- **Thermal solver:** see [Thermal solver design](docs/thermal-solver.md) when
  working on the thermal model or numerical methods.
- **Standards:** EN 1992-1-2:2004 and ACI 440.11-22 (FRP). Each standard is a
  data module, so EC2 2023 can be added later.
- **Stack:** Rust compiled to WASM and run in a Web Worker, plus a native CLI
  built from the same crate.
  - UI: React + Tailwind (Vite), Three.js (r3f), Konva, ECharts/Plotly and KaTeX.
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
  gives X, the standard says Y, Calcina gives Y".
- **License:** AGPL-3.0-or-later.
  - The UI is in Spanish and English, with i18n from day 1.
  - Didactic content is written in Spanish first.
