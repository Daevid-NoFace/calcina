# Roadmap

Status of the project. Agents: read this file before starting, and update it
when a step finishes. Mark steps `[x]` and keep **Current step** accurate.

**Current step:** M0 is done (PR #1, `develop` → `main`). Next is planning M1.

## M0: Toolchain and 1D solver (done)

- [x] Cargo workspace and `pyrosec-core` crate
- [x] LICENSE (AGPL-3.0-or-later), README crediting SCBEAM, `.gitignore`
- [x] `thermal1d`: `Material`, `Slab`, Thomas solver, backward-Euler `solve`
      with fixed-temperature faces
- [x] Validation against the semi-infinite erfc solution: max error 2.40 °C
      (31 nodes), 0.60 °C (61 nodes), convergence ratio 4.00
- [x] GitHub Actions CI: fmt, clippy `-D warnings`, test

## M1: Fire Lab (~3 months, first public release)

Rectangular section, ISO 834 fire, 2D FEM (T3, lumped mass, implicit), and an
animated heat map. Validated against EC2 Annex A profiles.

## Later milestones

- **M2:** section builder (parametric templates, live validation, automatic mesh)
- **M3:** steel reinforcement (500 °C isotherm, zone method) and the calc report
- **M4:** FRP and comparison
- **M5:** parametric fire (EN 1991-1-2 Annex A) with cooling
- **M6:** free polygon sections and didactic content

## Open questions

- Which FRP-at-temperature model to use (Bisby, Saafi or Nigro)
- The final tolerance for EC2 Annex A validation
- Hosting: GitHub Pages or Cloudflare Pages
- Whether the Pyrosec domain and trademark are free
