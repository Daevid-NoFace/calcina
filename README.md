<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/calcina-logo-dark.svg">
  <img alt="Calcina" src="docs/brand/calcina-logo-light.svg" width="320">
</picture>

# Calcina

Calcina calculates how fire changes the temperature, bending resistance and
shear resistance of concrete beams and slabs reinforced with steel, glass
fibre reinforced polymer (GFRP) or both. The web app runs the Rust solver
locally in WebAssembly. The native CLI uses the same solver for batch
calculations.

[Try the hybrid beam](docs/examples/hybrid-astm.json) · [Compare variants](#mechanical-comparisons) · [Reproduce a report](#reproducible-reports)

[Open Calcina](https://daevid-noface.github.io/calcina/) · [What's new in v0.4.1](CHANGELOG.md) · [Validation](#validation)

## Worked example — which check fails first?

[Open the interactive beam][beam] · [Download the project JSON](https://raw.githubusercontent.com/Daevid-NoFace/calcina/v0.3.0/docs/examples/reinforced-120.json) · [Read the calculation report (PDF)](https://github.com/Daevid-NoFace/calcina/releases/download/v0.3.0/reinforced-120.pdf)

A 300 × 500 mm beam faces an ISO 834 fire on both sides and the soffit for
120 minutes. Open **Resistance** at the saved **105 min** mark. The beam
still carries the applied bending moment, but its shear resistance has
already dropped below 35 kN.

| Check | Demand | Resistance at 105 min | Failure time |
| --- | ---: | ---: | ---: |
| Shear (Annex D) | 35 kN | 32.05 kN | **100.28 min** |
| Sagging bending, 500 °C isotherm (B.1) | 60 kN·m | 66.81 kN·m | 112.42 min |
| Sagging bending, zones (B.2) | 60 kN·m | 66.34 kN·m | 111.87 min |

**Shear governs.** The R90 label applies only to B.1 bending. Calcina
shows B.2 for comparison and interpolates failure times between minute samples.

![Beam B-01 temperature map and resistance curves at 105 minutes. Shear utilization is 109.2% and the first failure occurs at 100.28 minutes.](docs/screenshots/resistance.png)

The interactive link omits project identification. Open the
[complete file](docs/examples/reinforced-120.json) to reproduce the PDF
with the example title, element, author and notes.

[beam]: https://daevid-noface.github.io/calcina/#p=lZLNbsMgEITfZc57wHYcVdz6-xJRZFF7naAEsACnaSPevYKkrlqph55YLbMfzMAFJ_ZBOwtZEwL3sdQXeO5jXl8hGyEIe8hWiJQIo_YMCR3cXbMCYZi9ylOd0RayqgXBs7aj8z0btleKi9EZyM0FFrIhDFoZjuw7YyCrNUGVaiXSlhDd9CWtf0vrn9IQtffzFPIhP4R3hDCpXtvdda4VhCPvQkH27nST1cWSUZG9VseCGbv-0JlJZeOJoEokZcd0PHSj7g7WQK4F4bQ0IJs2ZeOT88XxUdndrHY5KbYgGG3nyJCVaLMlz19YqDk6EJS1fOYAucE9CA8gPILwBMIzCC_YEgzHvRuKRgcX9-xNKwQIH85yACHsWfmsnHRmby44aDtAYnLaRhDO32m8XwPIpZ1zM-dydB5SJFoGX5UHYVR9dnJ7RoJ3b5CCoO3A51IVRL0gqv8iqhuiWRD1X4j8Pf68wmqZb9I2pU8

## From section to calculation report

The English and Spanish workspaces share one project and one selected minute.
Expand each view below to see the same beam.

<details>
<summary><strong>Modeling</strong> — section, reinforcement and fire exposure</summary>

Choose a rectangle, slab, T or I section. Edit dimensions on the drawing
and assign fire, ambient or adiabatic conditions to each edge. Define bar
rows, stirrups, materials and fire design actions. Leave actions blank to
explore resistance curves without demand checks.

![Modeling the beam with three bottom bars, two top bars and two-legged stirrups](docs/screenshots/builder.png)

</details>

<details>
<summary><strong>Thermal analysis</strong> — temperature map and history</summary>

Track up to six points or bars. Compare the lower corner bar with the
central bar in the same row to see the effect of exposure on two adjacent
faces. The other traces follow the section centre and an upper corner bar.

![Temperature map, 500 °C contour and histories for the fire, section centre and three bars](docs/screenshots/results.png)

</details>

<details>
<summary><strong>Report</strong> — executive summary and A4 printing</summary>

Review critical warnings, resistance histories and the reduced section.
The report retains valid thermal results if the reinforcement layout blocks
mechanical checks. Select up to seven annexes, preview numbered A4 pages and
use **Print / PDF** to save a copy.

![English executive summary with bending class, failure times and the shear warning](docs/screenshots/report.png)

</details>

<details>
<summary><strong>Worked calculations</strong> — equations and numerical substitutions</summary>

In **Report**, select **F · Worked calculations** in the **Configure report**
panel. Choose which checks to show under **Annex F methods**. The example
includes all three. Each calculation uses the solver trace at the selected
minute. KaTeX displays the equations, substitutions, units and results
alongside references to the relevant clauses.

![Annex F showing retained area, concrete stress and block depth at 105 minutes](docs/screenshots/worked.png)

</details>

## Validation

### Mechanical checks

| Case | Reference | Calcina | Deviation |
| --- | --- | --- | --- |
| Mid-span bending at 120 min | [JRC90239, ch. 4](docs/validation/ec2_mechanical/README.md#published-mid-span-bending-example), 46 kN·m | 45.967 kN·m | 0.0714% absolute relative error |
| 5Ø12, 7Ø12, 9Ø12 | EN 1992-1-2:2004 Table 5.5, column 5, R60 / R90 / R120 | 62.31 / 102.74 / 171.98 min | +2.31 / +12.74 / +51.98 min |
| Original 3Ø16, 4Ø16, 5Ø16 | Same three targets | 51.01 / 88.44 / 155.55 min | −8.99 / −1.56 / +35.55 min |
| Twice as many bars at equal steel area | Original Ø16 layouts and loads | 64.83 / 104.64 / 173.32 min | +13.82 / +16.20 / +17.77 min |

The JRC check uses published steel temperatures and reduced geometry to
isolate bending equilibrium. Table 5.5 supplies duration targets for a
consistency check. The margins compare refined B.1 results with those
targets at 70% of each layout's cold design resistance. The Ø12 cases
were selected after the first two Ø16 layouts fell short. These comparisons
cover bending only.

[Full mechanical validation report](docs/validation/ec2_mechanical/README.md)
with sources, loads, mesh sensitivity and regression tolerances.

### GFRP beam comparisons

At 70 min under ASTM E119, Calcina gives 123.92 kN·m using the thesis
inputs and Saafi reductions. The two numerical references are 125.6 and
129.5 kN·m. For shear, Calcina exceeds the historical Saafi column on
all 12 beams by an average of 9.08 kN under the assumed E119 exposure.

The [GFRP validation report](docs/validation/frp/README.md#beam-comparisons)
also compares 18 temperature readings from two furnace tests. The largest
absolute differences are 46.65 °C for the bars and 58.73 °C for concrete.
The experiments do not establish the failure time of the thesis beam.

### Thermal solver

The transient 2D model uses linear triangles, lumped mass, backward Euler
and Picard iterations for radiation and temperature-dependent concrete
properties (EN 1992-1-2:2004 §3.3, lower-limit conductivity, 1.5% moisture).

| Case | Result |
| --- | --- |
| 1D semi-infinite solid, fixed surface temperature, vs erfc solution | max error 2.40 °C (31 nodes), 0.60 °C (61 nodes), convergence ratio 4.00 |
| Semi-infinite solid with convective boundary vs analytical (Incropera 6th ed. §5.7, case 3) | max error 1.57 °C |
| Steady 1D case with radiation vs hand calculation | 3.6e-4 °C |
| EN 1992-1-2:2004 Annex A slab 200 mm (Fig. A.2), 54 points to 240 min | max 9.7 °C, mean 2.9 °C |
| EN 1992-1-2:2004 Annex A beam 300×600 (Figs. A.7–A.8), 49 points at 60/90/120 min | max 23.8 °C, mean 7.0 °C |
| T beam 480×480 mm, mesh convergence (cells 40/20/10 mm, dt ∝ cell²) away from the re-entrant corners | error ratio 3.76 (3.87 at 20/10/5 mm), expected ≈ 4 |
| T beam, EC2 concrete, 60 min: boundary heat in vs stored enthalpy | relative imbalance 3.3e-6 |

Every Annex A point satisfies `|ΔT| ≤ max(5% of T_ref, 25 °C)`.
The web heat map agrees with the core solver at every node and minute
(< 1e-3 °C), and the web point interpolation equals the CLI output
(< 2e-3 °C). A project saved by the web app gives the same result in the CLI
([docs/examples/tee-web.json](docs/examples/tee-web.json): T max 942 °C at 60 min).
The [thermal validation report](docs/validation/ec2_annex_a/README.md)
documents sources, digitization and refinement sensitivity.
The [literature search](docs/validation/tee_search.md) found no published
temperature benchmark for T or I sections.

## Limitations

- Educational use only. Calcina does not certify fire resistance.
- Steel checks support concrete grades C20/25 to C50/60 and orthogonal
  section templates. The web app and CLI also calculate GFRP and hybrid
  [flexure](docs/validation/frp/README.md#flexure-on-the-reduced-section)
  and [one-way shear](docs/validation/frp/README.md#one-way-shear-on-the-reduced-section)
  for cylinder strengths of 21–50 MPa. GFRP stirrups require at least one
  longitudinal GFRP row for mechanical checks. Columns and torsion are
  outside scope.
- The zone method samples one profile per exposed edge. Review results
  near re-entrant corners where temperatures vary along the edge.
- Web app: at most 40 401 mesh nodes (a 2 × 2 m rectangle at 10 mm cells).
- The web app and CLI project files support ISO 834 and ASTM E119.
  Neither curve has a cooling phase.
- Bars take the interpolated concrete temperature at their centres.
  The thermal mesh does not model heat conduction through reinforcement.
- Spalling is not modelled (the UI shows a warning only).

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

Run a section from a project file, including files saved by the web app.

```sh
cargo run --release -p calcina-cli -- --project docs/examples/tee.json --out tee.csv
```

### Project files

Every file specifies a template with dimensions in mm, a fire curve and
duration in minutes. Edge exposures are optional. The CLI and WASM read all
three versions. The web editor opens all three versions and saves v3. Select a row or
stirrup to edit its material. The editor displays modulus in GPa and stores
MPa. In Resistance, imported anchorage fields stay in the current session
and clear on thermal changes. A reproducibility ZIP preserves these fields across sessions.

| Version | Fire | Reinforcement |
| --- | --- | --- |
| [1](docs/examples/tee.json) | `iso834` | Thermal only, no reinforcement |
| [2](docs/examples/reinforced.json) | `iso834` | Steel implicit in every row and stirrup |
| [3](docs/examples/hybrid-astm.json) | `iso834` or `astm_e119` | Explicit `material` on each row and on `stirrups` |

Versions 2 and 3 accept optional `reinforcement`, `materials` and `actions` objects.
For example, the following fields describe a bottom row of three 16 mm bars
with a 35 mm axis distance, C30/37 concrete and a 60 kN·m sagging design moment.
This example uses v3. To represent the same steel row in v2, omit `material`.

```json
{
  "reinforcement": { "bottom": [{ "n": 3, "diameter_mm": 16, "a_mm": 35, "material": { "type": "steel" } }] },
  "materials": { "f_ck_mpa": 30 },
  "actions": { "m_ed_fi_knm": 60 }
}
```

Steel uses the project-wide `materials.steel` and `materials.f_yk_mpa`.
GFRP requires positive design tensile strength `f_fu_mpa` and elastic modulus
`e_f_mpa`, both at 20 °C in MPa. Supply the design value after any applicable
environmental reduction. Calcina applies only the temperature factors and
does not convert guaranteed strength to design strength.
The [reduction model](docs/validation/frp/README.md)
defaults to `"bisby"` and also accepts `"saafi"`. Omit `t_g_c` when the glass
transition temperature in °C is unknown. The reader rejects unknown fields
and GFRP properties on steel.

The CLI and WASM [screen longitudinal GFRP anchorages](docs/validation/frp/README.md#anchorage-temperature--pyro-42)
against each row's `t_g_c`. Supply separate nodal temperature histories for
the two ends. A span calculation alone leaves this check unevaluated.
The warning does not verify bond capacity or change mechanical failure times.

For shear with GFRP stirrups, supply `reinforcement.stirrups.f_fb_mpa`,
the design strength of the bent portion at 20 °C in MPa. Use a positive
value at most equal to the stirrup's `material.f_fu_mpa`. The field belongs
beside `spacing_mm`. Earlier v3 files without this field still support
thermal analysis and flexure. Steel stirrups omit it.

The [hybrid example](docs/examples/hybrid-astm.json) uses illustrative GFRP
properties for the bottom bars and stirrups, with steel top bars. Run it
under ASTM E119 with the same heat-transfer coefficients as ISO 834.

```sh
cargo run --release -p calcina-cli -- --project docs/examples/hybrid-astm.json --out hybrid.csv
```

In Rust, `Project::from_json` upgrades older files in memory. Call
`Project::section` to validate geometry and mechanical values.
`Project::to_json` writes the upgraded project as v3.

### Report settings and sharing

Versions 2 and 3 also accept an optional `report` object. Files keep the identification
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

### Reproducible reports

The report uses EC2 for steel and ACI for longitudinal GFRP or hybrid layouts.
Annex C lists observed anchorage temperatures and gaps at each end. Reaching
Tg is a thermal warning independent of mechanical failure. Annex F shows the
solver trace, bar forces, convergence and equilibrium at the selected minute.

In **Report → Configure**, select completed comparisons for Annex G. Variants,
Bisby versus Saafi and sweeps can be included independently. An incomplete
sweep needs confirmation. Its plot covers the evaluated samples and its
table highlights endpoints, extrema, changes of mode and invalid cases.
Select the full table to include all evaluated samples. Page estimates assume
26 rows per page. Recalculate or deselect stale studies before printing or exporting.

**Reproducibility → Export ZIP** saves v3 projects A and optional B, imported
end fields, selected study settings, report options, solver outputs and app
version. Export omits report identities and notes by default. Review the
contents before sharing. Plain project JSON does not contain Annex G or
reproduction settings.

Open the ZIP with the project picker. Calcina accepts stored archives up to
256 MiB, checks SHA-256 digests and prompts before recalculation if the app
version differs. Digests detect corruption and do not authenticate the author.
A separate worker recalculates before replacing the open project. Cancel, any
edit or opening another file stops it and keeps the open project. The report
shows differences at import, including the largest nodal temperature deviation.
Absolute tolerances default to 0.1 °C, 0.01 kN·m, 0.01 kN and 0.01 min.
A ZIP carries its own tolerances, and the report flags them when they differ from
the defaults.
Modes and statuses must match exactly.

### Mechanical results

Use the [120-minute beam](docs/examples/reinforced-120.json) to export
temperatures, a separate resistance history and a single calculation trace.

```sh
cargo run --release -p calcina-cli -- --project docs/examples/reinforced-120.json \
  --out thermal.csv --check mechanical.csv --trace trace.json --trace-minute 105
```

All mechanical outputs require `--project`. Use distinct paths for input and
output files. `--out` selects the thermal CSV destination (stdout by default).
`--every` and `--points` affect only that CSV. The CLI performs one thermal
solve. Requesting `--results` or `--compare` retains all nodal temperatures
at each minute in memory (8 bytes per node per minute, including minute zero).
CSV and trace alone can stream without storing earlier frames.

| CLI output | WASM method on a retained `Simulation` | Contents |
| --- | --- | --- |
| `--check mechanical.csv` | | One row per minute, signed moments in kN·m and shear in kN, followed by design actions. Empty cells mean unavailable resistance or omitted demand. Known zeros remain zero. |
| `--results results.json` | `check(projectJson, endFieldsJson?)` | Curves, demand checks, failure times and bar and stirrup temperatures. GFRP results include anchorage warnings. |
| `--trace trace.json` | `trace(projectJson, minute)` | Both bending directions and the required shear directions with clause references and units. The CLI defaults to the final minute. Use `--trace-minute N` to choose another integer minute, including zero. |
| `--compare request.json --comparison pair.json` | `compare(projectJson, requestJson)` | A/B results or the requested sweep samples. |

The WASM methods accept projects and requests as JSON strings and return
the same JSON format as the CLI.
Resistance units in JSON are N·m and N. Mechanical edits reuse the retained
double-precision span temperatures. A change to geometry, exposure, fire or
duration requires a new simulation.

Steel retains its 500 °C isotherm, zone and Annex D outputs. With at least
one longitudinal GFRP row the CSV reports nominal ACI sagging and hogging
moments and shear. The full ACI result contains `method: "aci"`, `actions`,
`flexure`, `shear`, `times`, `bar_temperatures_c` and `anchorage`.
The trace uses `aci` in sagging, hogging order. Missing `f_fb_mpa` on GFRP
stirrups leaves `shear` null and `shear_error` set to `missing_bend_strength`.
An active shear demand then makes the combined failure time indeterminate.

#### Anchorage fields

Pass `--end-fields ends.json` with `--results`, or supply the same JSON as
the optional second argument of `check`. Each supplied `start` or `end`
array has exactly `duration_min + 1` entries. Each entry is either `null`
for a gap or one temperature in °C per mesh node. Use the same section and
cell size as the span. Node order follows the full thermal CSV at one
minute or `inspect(projectJson, true).mesh_nodes` (flat x, y pairs in m).
An omitted end stays unknown. The span never supplies missing end fields.

For the 60-minute hybrid beam, this synthetic observation at the start
anchorage triggers the warning without changing failure times.

```js
const mesh = inspect(projectJson, true)
const start = Array(61).fill(null)
start[43] = Array(mesh.nodes_count).fill(125)
mesh.free()
const results = JSON.parse(simulation.check(projectJson, JSON.stringify({ start })))
// results.anchorage.bottom[0].first_minute is 43
```

#### Mechanical comparisons

In the web app, open **Comparison** and duplicate the current project A
or load a compatible project B. B stays in memory until a new project opens
or the page reloads. Export B as a separate v3 file to keep it. Apply edits
to B to refresh the curves. Changes to A's thermal inputs block comparison
until you synchronize B or restore compatible inputs.

**Models** compares Bisby and Saafi on A or B without changing either
project. **Sweep** accepts an ordered list or a start, end and step, with
up to 10,000 values. Use decimal points and separate values with spaces.
Cancel between batches and resume with the same project and parameters.
Triangles mark survival through the last minute. Only observed failures
count toward the latest failure time. Export tables as CSV and plots as
SVG or PNG. Project links contain A only.

Run both GFRP models and export the original project's results in one solve.

```sh
printf '%s\n' '{"kind":"models"}' > models.json
cargo run --release -p calcina-cli -- --project docs/examples/hybrid-astm.json \
  --out hybrid.csv --results results.json --compare models.json --comparison pair.json
```

The [comparison rules](docs/validation/frp/README.md#mechanical-comparisons)
apply to all three request types.

- `{"kind":"models"}` sets every GFRP row and stirrup to Bisby in A and Saafi in B.
- For `"kind":"variants"`, set `project` to the complete project B object
  with the same thermal inputs as A. Each side selects EC2 isotherm and Annex D
  for steel or ACI for longitudinal GFRP. Both pair requests return `a`, `b`,
  signed minute differences B − A and `failure_delta_min`. The time difference
  is available only for identical actions and two known first failures.
- `{"kind":"sweep","parameter":"n","face":"bottom","row":0,"values":[3,2.5,4]}`
  returns ordered `{value, times, error}` samples. Here 2.5 fails the integer
  check and the third sample still runs. Use `a_mm`, `diameter_mm`, `n` or
  `f_fu_mpa` with a zero-based row on `bottom` or `top`. For `f_ck_mpa` omit
  both `face` and `row`. Supply nonzero actions in the base project to obtain
  failure times. The hybrid example omits actions. A sweep accepts up to
  10,000 values.

For example, compare the hybrid beam with a second layout that moves
the first bottom row to 50 mm from the bottom and sides.

```js
const projectB = JSON.parse(projectJson)
projectB.reinforcement.bottom[0].a_mm = 50
const requestJson = JSON.stringify({ kind: 'variants', project: projectB })
const pair = JSON.parse(simulation.compare(projectJson, requestJson))
```

## Development

Commands (fmt, clippy, test, `pnpm build`, `pnpm test`) and conventions are in
[AGENTS.md](AGENTS.md).

## Predecessor

Calcina is the successor of **SCBEAM**, the author's 2021 undergraduate thesis
(Ingeniería Informática, CUJAE) on bending and shear checks of FRP-reinforced
concrete beams under fire.

[Nine regression tests](docs/validation/frp/README.md#scbeam-regressions)
cover the seven known SCBEAM calculation issues. Run them with
`cargo test -p calcina-core --test scbeam`. They require only Rust.

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE).
