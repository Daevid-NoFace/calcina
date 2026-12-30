# Changelog

All notable changes to this project are documented here, following
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.6.0] - 2026-12-30

### Added

- EN 1991-1-2 Annex A parametric fires with heating and cooling. Enter the
  opening factor, thermal inertia, fire load density and growth rate in
  the web editor or a [project file](docs/examples/parametric-beam.json).
- Full-cycle bending and shear checks for steel, GFRP and hybrid sections.
  The first failure still governs after recovery. If cooling is incomplete,
  Calcina reports it instead of claiming survival.
- Shared event navigation, synchronized gas and resistance curves, and
  separate map layers for accumulated damage, its outline and the current
  500 °C isotherm.
- Annex A calculation traces in the CLI, WASM and report. The bilingual
  manual explains the method limits and the temperatures governing strength.

### Changed

- The editor saves project format v4. Calcina still reads v1–v3. Older
  versions of Calcina cannot open v4 files.
- Parametric fires allow up to 480 minutes within the web memory budget.
  ISO 834 and ASTM E119 retain their previous duration limits.

### Limitations

- Parametric fires have no R rating or zone method result. The 500 °C
  check flags results outside the opening and width limits as numerical only.
- Additional concrete strength loss during cooling is omitted. A 208 °C
  discrepancy at the exposed corner in a [SAFIR comparison](docs/validation/parametric_fire/README.md#cooling-benchmarks)
  remains unresolved.

## [0.5.1] - 2026-12-29

### Changed

- The manual says what the Tg warning needs to be evaluated and how shear is calculated
  with GFRP bars.

The calculation methods and the project format are unchanged from v0.5.0.

## [0.5.0] - 2026-12-29

### Added

- A user manual in Spanish and English, opened with the new help button: contents,
  index and short topics that can be printed and lead to the screen they describe.

### Fixed

- The 500 °C isotherm check no longer reports an R class with the ASTM E119 curve, as
  EN 1992-1-2 defines the classes for the ISO 834 standard fire. It gives a threshold in minutes
  instead.

Resistance curves, failure times and the project format are unchanged from v0.4.3.

## [0.4.3] - 2026-12-23

### Added

- A short notice over the worked example, with a button to start from a blank
  section.
- Shared links to the web app now show a title, description and image preview.

### Changed

- A first visit without a project link opens a solved 300 × 500 mm beam in the
  resistance view instead of an empty section.
- The project file, report and mechanical output reference moved from the README to
  `docs/reference.md`.

The calculation methods and the project format are unchanged from v0.4.2.

## [0.4.2] - 2026-12-23

### Added

- The report flags a restored ZIP whose reproduction tolerances differ from the
  defaults.
- Restoring a ZIP shows its progress and can be cancelled.
- The published web app has a Content Security Policy. It blocks injected scripts
  and connections to other sites.

### Changed

- Text cells in exported CSV files that a spreadsheet would run as a formula start
  with a single quote. Numbers are unchanged.
- The CLI and the solver reject sweeps with more than 10,000 values, the limit
  the web app already had.

### Fixed

- Sections with a detail thinner than 0.001 mm are now rejected with a clear
  message instead of failing with `unreachable` or, at some sizes, reporting
  20 °C throughout. A failed factorization is now an error instead of a crash.
- An unexpected error while showing the page no longer leaves it blank. The app
  explains what happened and offers to try again or start over.
- Anchorage fields and variant B files now have a size limit, like project files.
  The limit for anchorage fields follows the section mesh and the fire duration.
- Closing the ZIP notice, editing or opening another file while a ZIP was being
  checked left the calculation running. After closing the notice, the ZIP still
  replaced the open project.
- Editing, opening a file or pasting another link while a project link was
  loading stopped the address from following the project for that session.
- Progress bars use the app colours.
- The CLI checks the 1,000,000 node limit on the real mesh, not only on an
  estimate.

The calculation methods and the project format are unchanged from v0.4.1.

## [0.4.1] - 2026-12-23

### Fixed

- Adding a reinforcement row with the default steel material no longer
  leaves the web app blank.
- Row placement controls wait for section validation to become available,
  preventing a misleading spacing warning while WebAssembly loads.
- Adding or duplicating a row now checks the proposed layout before
  updating the drawing. New rows can start with fewer bars to fit the
  available space. Duplicates keep the original bar count, diameter and
  material. If placement fails, the existing layout stays visible.

### Changed

- In Modeling, the reinforcement editor opens beside the section with
  a line to the selected bar or stirrup. Phones retain the bottom sheet.

The solver and project format are unchanged from v0.4.0.

## [0.4.0] - 2026-12-23

### Added

- ASTM E119 fire exposure and GFRP or hybrid reinforcement for beams and
  slabs. Use the [hybrid example](docs/examples/hybrid-astm.json) to explore
  bending, shear and the Bisby and Saafi material models.
- Anchorage temperature histories with independent warnings when an observed
  end temperature reaches the glass transition temperature.
- Variant comparisons, material model comparisons and parameter sweeps in
  the web app, CLI and WebAssembly. Compatible variants reuse the thermal
  calculation.
- Spanish and English reports with GFRP calculations, an optional comparison
  annex and reproducibility archives. Importing an archive recalculates
  results and compares them with the saved reference.
- [GFRP benchmark comparisons](docs/validation/frp/README.md#beam-comparisons)
  and regression tests for seven legacy SCBEAM defects. Experimental
  validation of mechanical failure times remains open.

### Changed

- The web editor saves project format v3 with explicit reinforcement materials.
  It still opens v1 and v2 projects. Older readers may reject v3 files.

## [0.3.1] - 2026-12-21

### Changed

- The web app adapts Modeling, Thermal analysis, Resistance and Report to
  desktop, tablet and phone screens. Navigation and inspector panels can
  collapse to give the section drawing and charts more space.
- The temperature map and resistance curves share a playback timeline.
  The selected minute, tracked points and bar selection carry across views.
- Resistance separates the first failure time from demand, resistance
  and utilization at the selected minute. The report view keeps the
  calculation summary, annex settings and A4 preview together.

The solver and project format are unchanged. Existing v1 and v2 projects
still open.

## [0.3.0] - 2026-12-18

### Added

- Steel-reinforced beams and slabs under ISO 834 fire. Calcina evaluates
  sagging and hogging bending with the 500 °C isotherm method (EN
  1992-1-2:2004 Annex B.1) and the zone method (B.2), plus shear with
  and without stirrups (Annex D).
- Modeling tools for longitudinal bar rows, stirrups, concrete and steel
  properties, fire design actions and an optional load reduction helper.
- Resistance charts with reduced-section overlays, minute-by-minute
  utilization and interpolated failure times. The R class applies to B.1
  bending only. B.2 provides a numerical comparison.
- Calculation reports in English and Spanish with an executive summary,
  resistance histories, six selectable annexes, section diagrams and
  worked equations rendered with KaTeX. The A4 preview and browser print
  output share the same numbered pages.
- CLI exports for mechanical histories (`--check`) and calculation steps
  (`--trace`, `--trace-minute`). The web app uses the corresponding WASM
  methods `check()` and `trace()`.
- [Mechanical validation](docs/validation/ec2_mechanical/README.md)
  against the JRC mid-span example, EC2 Table 5.5 consistency checks and
  a study of bar distribution.
- [120-minute beam example](docs/examples/reinforced-120.json) with four
  temperature histories and a complete English report at minute 105.
  A WASM regression checks that shear fails before bending.
- Web: keyboard access to the temperature map. Tab focuses it; arrows move a cursor (Shift for a 10× step) that shows the temperature and is announced to screen readers, also outside the section; Enter or Space adds a point. Mouse hover and click are unchanged.

### Changed

- Project JSON v2 stores optional reinforcement, materials, actions and
  report settings. Version 1 thermal files still open. Shared URLs omit
  the project name, element, author and notes.
- Modeling, thermal analysis, resistance and report views share the same
  project. Mechanical edits reuse the thermal solution. Invalid reinforcement
  layouts leave valid thermal results available for review.
- The temperature map now tracks up to six points or bars, up from three
  fixed points. Tracked bars follow compatible layout edits.
- CI: third-party actions are pinned to commit SHAs and cargo runs with `--locked`; the shareable-link base64 padding regex is bounded (SonarQube findings).

## [0.2.1] - 2026-12-11

### Fixed

- Web: the temperature map card no longer stretches to the builder's height, which left a blank gap under the map; the README screenshot is retaken.

## [0.2.0] - 2026-12-10

### Added

- README: v0.2.0 features, T-beam validation rows, project files in the CLI, and screenshots of the builder and the results (`docs/screenshots/`).
- Web: save and open the project JSON, and a shareable link. "Guardar" downloads the pretty project file (`calcina-<template>.json`); "Abrir…" loads one (schema errors are rejected with a translated message and the builder is left untouched; geometry errors load so they can be fixed). The address bar follows the valid section as `#p=<base64url(deflate-raw(json))>` (native streams, no dependency), and "Copiar enlace" copies it; links are read at load and on `hashchange`. `docs/examples/tee-web.json` is the web's own output, checked byte-for-byte and run by the CLI in tests.
- Web: section builder. Templates rectangle, slab, T and I with editable dimensions on a scaled drawing (plus a collapsible field grid), per-edge exposure painted with a brush (fire, ambient, adiabatic), live validation with translated core error messages (the calculation is blocked while invalid), optional mesh overlay with the node count, ES/EN. The results map marks fire and adiabatic edges from the computed result, and shows the slab strip as a wide 1D band. Replaces the rectangle form and its beam/slab presets.
- WASM: `inspect(project_json, with_mesh)` validates a project without solving (stable error codes and params, raw template outline and default exposure, node count, optional mesh); `simulate` also returns the per-edge `exposure`.
- Web: the map, isotherms, tooltip, pins and T-t chart work on any section mesh: `simulate` takes a project JSON and returns nodes, triangles and the outline; the web rasterizes, contours and samples per triangle instead of assuming a rectangular grid (temperatures unchanged; the map border is now the section outline, a 1.5 px stroke, instead of the box ring).
- Core: point location on any mesh (`Mesh::locate`, `Mesh::interpolate`, barycentric); `Section::interpolate` and `Section::cells` (rectangle-only) are removed. CLI `--points` now works on any section and rejects points outside it.
- CLI: `calcina --project case.json` runs any project-file section (T, I, rectangle, slab) with its per-edge exposure and duration; `--cell`, `--every`, `--points` and `--out` work as before. Flag-based output is unchanged.
- Core: versioned project file (`calcina_core::project`, JSON v1): section template (rect, slab, T, I; lengths in mm), optional per-edge exposure, fire and duration; strict schema with typed errors. Example in `docs/examples/tee.json`. `Template` exposes the raw template outlines.
- Validation of the solver on a T section: mesh convergence test (error ratio about 4 away from the re-entrant corners) and a discrete energy-balance test (imbalance 3e-6); record of the literature search for a published T/I benchmark (`docs/validation/tee_search.md`).
- Core: clipped-grid mesher `Mesh::orthogonal` for any orthogonal polygon (T, I, L, ...); boundary edges are tagged by polygon edge. `Section::mesh` now meshes every section.
- Calcina logo (symbol, horizontal logo, monochrome and dark variants) in `docs/brand/`; new favicon (SVG with dark mode, PNG 32 px, Apple touch icon); logo in the app header and README.

### Changed

- WASM: the 100..2000 mm bounding-box limit is replaced by a mesh cap of 40 401 nodes (the former largest case), so the slab template runs.
- Meshes have at least 4 cells per axis interval (`N_MIN`): the CLI's very coarse `--cell` now yields 4 cells, and the 10 mm slab strip gets 4 cells across instead of 1.
- Core: `RectSection` is replaced by `Section`, an orthogonal polygon with an exposure per edge (templates rectangle, slab, T and I; typed `SectionError`). Results unchanged; only rectangles can be meshed until M2.3.
- UI font is IBM Plex Sans (was Inter); the T–t chart uses the page font.
- Renamed the project from Pyrosec to Calcina (name clash with Promat PYROSEC® fire-rated glass). Crates are now `calcina-core`, `calcina-cli`, `calcina-wasm`; the binary is `calcina`; the web app moves to /calcina/.

## [0.1.0] - 2026-12-04

### Added

- 1D transient solver (finite differences, backward Euler), validated against
  the erfc solution; GitHub Actions CI.
- Structured T3 mesh and 2D FEM backward Euler with `faer` sparse Cholesky.
- Convection and radiation boundaries with Picard iteration; ISO 834 curve.
- EN 1992-1-2:2004 thermal properties (moisture peak, lower-limit
  conductivity) and maximum temperature per node.
- Validation against EN 1992-1-2 Annex A slab and beam profiles.
- `pyrosec` CLI with CSV export.
- Web Fire Lab: WASM solver in a Web Worker, heat map, isotherms, T-t chart at
  pinned points, ES/EN interface, spalling note.
- Deploy of the web app to GitHub Pages from CI on pushes to `main`.

[Unreleased]: https://github.com/Daevid-NoFace/calcina/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/Daevid-NoFace/calcina/compare/bf2f8d215615d79de4d4a6581012d4f8604bd5ea...v0.6.0
[0.5.1]: https://github.com/Daevid-NoFace/calcina/compare/v0.5.0...bf2f8d215615d79de4d4a6581012d4f8604bd5ea
[0.5.0]: https://github.com/Daevid-NoFace/calcina/compare/v0.4.3...v0.5.0
[0.4.3]: https://github.com/Daevid-NoFace/calcina/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/Daevid-NoFace/calcina/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/Daevid-NoFace/calcina/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Daevid-NoFace/calcina/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/Daevid-NoFace/calcina/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Daevid-NoFace/calcina/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/Daevid-NoFace/calcina/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Daevid-NoFace/calcina/releases/tag/v0.2.0
[0.1.0]: https://github.com/Daevid-NoFace/calcina/releases/tag/v0.1.0
