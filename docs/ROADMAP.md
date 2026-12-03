# Roadmap

Status of the project. Agents: read this file before starting, and update it
when a step finishes. Mark steps `[x]` and keep **Current step** accurate.

**Current step:** M1 thermal core, step 2: conductivity assembly.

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

For each step, explain the numerical concept first, then implement it and add
the acceptance test. Keep earlier tests passing and run `cargo fmt --all`,
`cargo clippy --workspace --all-targets -- -D warnings`, and
`cargo test --workspace`. Each step is intended to be independently committable;
commits require the maintainer's permission. File names are provisional.

### Thermal core

1. [x] **Rectangular T3 mesh.** Generate nodes, oriented triangles, and boundary
   edges by face. Files: `crates/core/src/mesh.rs`, `crates/core/src/lib.rs`.
   Acceptance: verify counts, positive element areas, total area, boundary
   identification, and invalid inputs. Rust: structs, `Vec`, indexing, borrowing.
2. [ ] **Conductivity assembly.** Derive each T3 conductivity matrix from shape
   function gradients and assemble global contributions. Files:
   `crates/core/src/thermal2d.rs`, `crates/core/src/lib.rs`. Acceptance: compare
   an element against a hand calculation; check symmetry and zero interior flow
   for a uniform field. Rust: fixed-size arrays, iterators, mutable borrowing.
3. [ ] **Lumped mass.** Assemble nodal heat capacities. File:
   `crates/core/src/thermal2d.rs`. Acceptance: check equal shares for a uniform
   triangle and conservation of total heat capacity over the rectangle. Rust:
   vectors and connectivity iteration.
4. [ ] **Implicit time step with `faer`.** Solve a sparse backward-Euler system
   with constant properties and simple boundary conditions. Files:
   `crates/core/Cargo.toml`, `Cargo.lock`, `crates/core/src/thermal2d.rs`.
   Acceptance: solve a small system with known solution, preserve a uniform field
   with insulated boundaries, and check WASM compilation. Rust: dependencies,
   external types, representation conversions, error handling.
5. [ ] **Linear analytical validation.** Compare the 2D transient solver with
   an analytical solution and a one-dimensional case with `thermal1d`. File:
   `crates/core/src/thermal2d.rs`. Acceptance: record measured error and a tight
   bound; refine space and time with `dt ∝ dx²` and check convergence near
   second order in the asymptotic regime. Rust: test helpers and tolerances.
6. [ ] **EC2 thermal properties.** Implement temperature-dependent density,
   specific heat including the moisture peak, and lower-limit conductivity per
   EN 1992-1-2:2004 §3.3. Files: `crates/core/src/standards/mod.rs`,
   `crates/core/src/standards/ec2_2004.rs`, `crates/core/src/lib.rs`.
   Acceptance: reference values at limits and breakpoints, continuity where
   applicable, documented units, valid ranges and clauses. Rust: nested modules,
   piecewise expressions, possibly enums.
7. [ ] **Picard iteration.** Update material properties and solve repeatedly
   within each time step. File: `crates/core/src/thermal2d.rs`, plus the EC2
   module if needed. Acceptance: constant properties reproduce the linear step;
   variable-property case converges; iteration limit reports failure explicitly.
   Rust: `Result`, error enums, ownership and borrowing across iterations.
8. [ ] **ISO 834 and convection.** Evaluate gas temperature and assemble
   convective boundary contributions by face. Files: `crates/core/src/fire.rs`,
   `crates/core/src/thermal2d.rs`, `crates/core/src/lib.rs`. Acceptance: check
   independently calculated curve values, zero flux at equal temperatures,
   uniform equilibrium, and face selection. Rust: structs and enums for faces
   and boundary conditions.
9. [ ] **Radiation.** Add radiative exchange, using kelvin in fourth powers and
   updating boundary terms in Picard iteration. Files:
   `crates/core/src/thermal2d.rs`, possibly `crates/core/src/fire.rs`.
   Acceptance: zero flux at equal temperatures, correct flux direction, agreement
   with a hand calculation, and convergence in an integrated case. Rust: reuse
   existing types and handle invalid physical values explicitly.
10. [ ] **EC2 Annex A validation.** Compare at least one slab and one beam profile
    where traceable public data are available. Files:
    `crates/core/src/thermal2d.rs`, possibly `crates/core/tests/data/` and
    reference documentation in `docs/`. Acceptance: compare multiple points and
    times; document source, edition, digitization uncertainty, geometry, material
    and boundary assumptions, mesh, time step, measured maximum error and
    refinement sensitivity. Target: ±5% or ±25 °C, with the precise rule and
    final bound still open. Rust: reference data in tests and separation of data
    from numerical logic.

The animated heat map and public release remain part of M1; their detailed steps
have not yet been planned.

## Later milestones

- **M2:** section builder (parametric templates, live validation, automatic mesh)
- **M3:** steel reinforcement (500 °C isotherm, zone method) and the calc report
- **M4:** FRP and comparison
- **M5:** parametric fire (EN 1991-1-2 Annex A) with cooling
- **M6:** free polygon sections and didactic content

## Open questions

- Which FRP-at-temperature model to use (Bisby, Saafi or Nigro)
- The final tolerance for EC2 Annex A validation
- Annex A figures, geometries, times, data permissions, digitization uncertainty,
  and the exact rule for combining relative and absolute tolerances
- Boundary conditions on unexposed faces for each selected Annex A reference
- Picard norm, tolerance, iteration limit, failure handling and need for damping
- EC2 property behavior outside tabulated ranges and exposed moisture options
- When to add the general θ-method beyond default backward Euler
- `faer` version, features, sparse representation and WASM compatibility
- Detailed WASM, interface and publication steps for the remainder of M1
- Hosting: GitHub Pages or Cloudflare Pages
- Whether the Pyrosec domain and trademark are free
