<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/calcina-logo-dark.svg">
  <img alt="Calcina" src="docs/brand/calcina-logo-light.svg" width="320">
</picture>

# Calcina

Calcina (formerly Pyrosec) is a fire resistance analysis tool for reinforced concrete sections (steel and FRP),
with a transient thermal solver written in Rust.

## Try it

<https://daevid-noface.github.io/calcina/>

<p>
  <img alt="Section builder: T beam with fire, ambient and adiabatic edges and its mesh" src="docs/screenshots/builder.png" width="280">
  <img alt="Temperature map of the T beam at 60 min with isotherms, two points and their temperature-time curves" src="docs/screenshots/results.png" width="420">
</p>

## What v0.2.0 does

- Section builder with rectangle, slab, T and I templates: dimensions are
  edited on the drawing, and each edge is painted with a brush as exposed to
  the ISO 834 fire, at ambient temperature, or adiabatic. Invalid sections are
  explained (translated) and not run; the mesh and its node count can be shown.
- Projects are versioned JSON files: save and open them in the web app, run
  them with the CLI, or share a section as a link (`#p=…` in the URL).
- 2D transient FEM: linear triangles (T3), lumped mass, backward Euler, and
  Picard iterations for radiation and for the temperature-dependent
  properties of EN 1992-1-2:2004 §3.3 (including the moisture peak and the
  lower-limit conductivity).
- Web app (Spanish/English): heat map on any section mesh with isotherms from
  100 to 1000 °C, temperature-time chart at up to 3 points, maximum
  temperature per node.
- Native CLI that writes the same results as CSV.

## Validation

| Case | Result |
| --- | --- |
| 1D semi-infinite solid, fixed surface temperature, vs erfc solution | max error 2.40 °C (31 nodes), 0.60 °C (61 nodes), convergence ratio 4.00 |
| Semi-infinite solid with convective boundary vs analytical (Incropera 6th ed. §5.7, case 3) | max error 1.57 °C |
| Steady 1D case with radiation vs hand calculation | 3.6e-4 °C |
| EN 1992-1-2:2004 Annex A slab 200 mm (Fig. A.2), 54 points to 240 min | max 9.7 °C, mean 2.9 °C |
| EN 1992-1-2:2004 Annex A beam 300×600 (Figs. A.7–A.8), 49 points at 60/90/120 min | max 23.8 °C, mean 7.0 °C |
| T beam 480×480 mm, mesh convergence (cells 40/20/10 mm, dt ∝ cell²) away from the re-entrant corners | error ratio 3.76 (3.87 at 20/10/5 mm), expected ≈ 4 |
| T beam, EC2 concrete, 60 min: boundary heat in vs stored enthalpy | relative imbalance 3.3e-6 |
| [EC2 Table 5.5, column 5](docs/validation/ec2_mechanical/README.md), 500 °C method at 70% of each layout's cold design resistance | 5Ø12, 7Ø12 and 9Ø12 meet R60, R90 and R120 at 62.31, 102.74 and 171.98 min, respectively. |
| Original Ø16 regression cases, same loading rule | 3Ø16 and 4Ø16 fall short of R60 and R90 (51.01 and 88.44 min). 5Ø16 meets R120 (155.55 min). |
| [Bar distribution sensitivity](docs/validation/ec2_mechanical/README.md#sensitivity-to-bar-distribution), twice as many bars at equal steel area and unchanged load | Failure times increase to 64.83, 104.64 and 173.32 min, respectively. |
| [JRC90239, mid-span bending at 120 min](docs/validation/ec2_mechanical/README.md#published-mid-span-bending-example), prescribed bar temperatures | 45.967 vs 46 kN·m, relative error 0.0714% |

Annex A acceptance rule: |ΔT| ≤ max(5 % of T_ref, 25 °C) at every point; all
points pass. The web heat map equals the core solve at every node and minute
(< 1e-3 °C), and the web point interpolation equals the CLI output
(< 2e-3 °C). A project saved by the web app gives the same result in the CLI
([docs/examples/tee-web.json](docs/examples/tee-web.json): T max 942 °C at 60 min).
Sources, digitization and refinement sensitivity:
[docs/validation/ec2_annex_a/README.md](docs/validation/ec2_annex_a/README.md).
No published temperature benchmark for T or I sections was found; the search
is recorded in [docs/validation/tee_search.md](docs/validation/tee_search.md).

## Limitations

- Orthogonal templates only (rectangle, slab, T, I); free polygons come in M6.
- Web app: at most 40 401 mesh nodes (a 2 × 2 m rectangle at 10 mm cells).
- ISO 834 fire only, no cooling phase.
- Reinforcement is ignored thermally.
- Spalling is not modelled (the UI shows a warning only).
- Not a certified design tool: it is didactic, and its results are traceable
  to standard clauses.

## Run the web app

Prerequisites: Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli`
exactly `0.2.130` (`cargo install wasm-bindgen-cli --version 0.2.130 --locked`),
Node 24 and pnpm.

```sh
cd web && pnpm install && pnpm dev
```

`pnpm dev` serves at `/`; the production build (`pnpm build`) uses base `/calcina/`
for GitHub Pages.

## Command-line use

```sh
cargo run --release -p calcina-cli -- --b 300 --h 600 --fire bottom,left,right --minutes 120 --out beam.csv
```

Lengths in mm, ISO 834 fire on the listed faces, unlisted faces at 20 °C
(`--adiabatic` for symmetry planes). Output: CSV of temperature and running
maximum per node (or per `--points "x,y;x,y"`) every `--every` minutes. See `--help`.

Any section from a project file (the same JSON the web app saves):

```sh
cargo run --release -p calcina-cli -- --project docs/examples/tee.json --out tee.csv
```

The project file (`"version": 2`) holds the template and its dimensions in mm,
an optional exposure per edge, the fire (`"iso834"`) and the duration in
minutes. The CLI and web app also read version 1 thermal projects. See
[docs/examples/](docs/examples/).

Version 2 accepts optional `reinforcement`, `materials` and `actions` objects.
For example, the following fields describe a bottom row of three 16 mm bars
with a 35 mm axis distance, C30/37 concrete and a 60 kN·m sagging design moment.
Mechanical inputs are validated on load.

```json
{
  "reinforcement": { "bottom": [{ "n": 3, "diameter_mm": 16, "a_mm": 35 }] },
  "materials": { "f_ck_mpa": 30 },
  "actions": { "m_ed_fi_knm": 60 }
}
```

### Report settings and sharing

Version 2 also accepts an optional `report` object. Files keep the identification
fields in plain text. Both the live URL and **Copy link** omit the entire
`identity` object. Save the JSON file to retain these fields across reloads.
Links still include the section, mechanical inputs and public report settings.
No computed results are saved.

```json
{
  "report": {
    "identity": { "project": "Example", "element": "B1", "author": "A", "notes": "" },
    "language": "es",
    "minute": 30,
    "directions": "auto",
    "annexes": ["A", "B", "C", "D", "E"],
    "methods": ["isotherm500", "zones", "shear"],
    "pins": [
      { "kind": "point", "x_mm": 80, "y_mm": 100, "num": 1, "color": 0 },
      { "kind": "bar", "face": "bottom", "row": 0, "index": 1, "num": 2, "color": 1 }
    ]
  }
}
```

The report language defaults to the interface language at creation or import.
The selected minute defaults to 60, capped at the simulation duration.
`auto` follows the applied moment sign and includes both directions for zero
or missing moment. Use `both` to always include both. The summary is mandatory.
Annexes A–E default on. Annex F defaults off with all methods selected.
Up to six pins share the map's order, increasing label numbers and unique
colour slots (0–5). Bar rows and indices start at zero on each face.
Older readers that reject unknown fields cannot read files containing `report`.

### Mechanical results

Use the [reinforced beam example](docs/examples/reinforced.json) to export
temperatures, a separate resistance history and a single calculation trace.

```sh
cargo run --release -p calcina-cli -- --project docs/examples/reinforced.json \
  --out thermal.csv --check mechanical.csv --trace trace.json --trace-minute 30
```

Both mechanical options require `--project` and work independently.
`--out` still selects the thermal CSV destination (stdout by default).
`--every` and `--points` affect only the thermal CSV. Use distinct file paths.

- `--check mechanical.csv` writes one row per minute, including minute zero.
  Columns give signed sagging and hogging moments for the 500 °C and zone
  methods (kN·m), shear resistance (kN), and the supplied design moment and
  shear in the same units. Empty cells indicate unavailable resistance or
  omitted demand. A known zero is written as zero.
- `--trace trace.json` writes the final minute by default. Select any integer
  minute from zero through the duration with `--trace-minute N`. The JSON
  includes both bending directions per method and the required shear
  directions, with clause references and units.

The worker retains one WASM simulation with double-precision nodal
temperatures. Only display copies use single precision. On that simulation,
`check(projectJson)` returns JSON with the curves, demand checks, failure
times, applicable classification and bar and stirrup temperatures.
`trace(projectJson, minute)` returns the same JSON format as the CLI trace.
Moment and shear resistances in JSON use N·m and N. Mechanical edits reuse
the thermal history. Changes to geometry, exposure, fire or duration replace it.

## Development

Commands (fmt, clippy, test, `pnpm build`, `pnpm test`) and conventions are in
[AGENTS.md](AGENTS.md).

## Predecessor

Calcina is the successor of **SCBEAM**, the author's 2021 undergraduate thesis
(Ingeniería Informática, CUJAE) on bending and shear checks of FRP-reinforced
concrete beams under fire.

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE).
