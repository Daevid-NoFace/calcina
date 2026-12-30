# Reference

## Project files

Every file specifies a template with dimensions in mm, a fire curve and
duration in minutes. Edge exposures are optional. The core reads versions 1 to 4.
The CLI and WASM accept all four versions. The web editor
saves v4. Select a row or
stirrup to edit its material. The editor displays modulus in GPa and stores
MPa. In Resistance, imported anchorage fields stay in the current session
and clear on thermal changes. A reproducibility ZIP preserves these fields across sessions.

| Version | Fire | Reinforcement |
| --- | --- | --- |
| [1](examples/tee.json) | `iso834` | Thermal only, no reinforcement |
| [2](examples/reinforced.json) | `iso834` | Steel implicit in every row and stirrup |
| [3](examples/hybrid-astm.json) | `iso834` or `astm_e119` | Explicit `material` on each row and on `stirrups` |
| [4](examples/parametric-sx042a.json) | Same nominal strings or a `parametric` object | Same as v3 |

The v4 example uses the gas inputs from [SX042a](validation/parametric_fire/README.md).
The section and duration are illustrative. All four fields are required.

```json
{ "fire": { "parametric": { "o": 0.1024, "b": 1234, "q_td": 181.8, "growth": "medium" } } }
```

- `o` is the opening factor [m^½], 0.02 to 0.20.
- `b` is the thermal inertia [J/(m²·s^½·K)], 100 to 2200.
- `q_td` is the design fire load per total enclosure area [MJ/m²], 50 to 1000.
- `growth` is `slow`, `medium` or `fast`.

Limits are inclusive. The reader also rejects a non-positive correction
factor in (A.10). Only the inputs are saved. The gas curve is rebuilt on load.

Versions 2 to 4 accept optional `reinforcement`, `materials` and `actions` objects.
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
The [reduction model](validation/frp/README.md)
defaults to `"bisby"` and also accepts `"saafi"`. Omit `t_g_c` when the glass
transition temperature in °C is unknown. The reader rejects unknown fields
and GFRP properties on steel.

The CLI and WASM [screen longitudinal GFRP anchorages](validation/frp/README.md#anchorage-temperature--pyro-42)
against each row's `t_g_c`. Supply separate nodal temperature histories for
the two ends. A span calculation alone leaves this check unevaluated.
The warning does not verify bond capacity or change mechanical failure times.

For shear with GFRP stirrups, supply `reinforcement.stirrups.f_fb_mpa`,
the design strength of the bent portion at 20 °C in MPa. Use a positive
value at most equal to the stirrup's `material.f_fu_mpa`. The field belongs
beside `spacing_mm`. Earlier v3 files without this field still support
thermal analysis and flexure. Steel stirrups omit it.

The [hybrid example](examples/hybrid-astm.json) uses illustrative GFRP
properties for the bottom bars and stirrups, with steel top bars. Run it
under ASTM E119 with the same heat-transfer coefficients as ISO 834.

```sh
cargo run --release -p calcina-cli -- --project docs/examples/hybrid-astm.json --out hybrid.csv
```

In Rust, `Project::from_json` upgrades older files in memory. Call
`Project::section` to validate geometry and mechanical values.
`Project::to_json` writes the upgraded project as v4.

## Report settings and sharing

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

## Reproducible reports

The report uses EC2 for steel and ACI for longitudinal GFRP or hybrid layouts.
For a parametric fire the cover keeps the full-cycle outcome separate from
the selected minute. Report Annex A reproduces the gas-curve inputs,
regime, coefficients, times, temperatures, cooling slope and equation
references from the [thermal trace](#thermal-trace). Annex B distinguishes
nominal validation from the open SAFIR discrepancy. In Annex C, T is the
current bar reading and T* is the temperature used in the strength check.
A dash indicates missing evidence. The reported stirrup leg temperatures
at P govern shear. See [parametric fire results](#parametric-fire-results).

Annex C lists observed anchorage temperatures and gaps at each end. Reaching
Tg is a thermal warning independent of mechanical failure. Annex F shows the
solver trace, bar forces, convergence and equilibrium at the selected minute.

In **Report → Configure**, select completed comparisons for Annex G. Variants,
Bisby versus Saafi and sweeps can be included independently. An incomplete
sweep needs confirmation. Its plot covers the evaluated samples and its
table highlights endpoints, extrema, changes of mode and invalid cases.
Select the full table to include all evaluated samples. Page estimates assume
26 rows per page. Recalculate or deselect stale studies before printing or exporting.

**Reproducibility → Export ZIP** saves v4 projects A and optional B, imported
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

## Thermal trace

Export the gas curve with or without reinforcement. For a cooling failure
with steel, use [parametric-beam.json](examples/parametric-beam.json).

```sh
cargo run --release -p calcina-cli -- --project docs/examples/parametric-sx042a.json \
  --thermal-trace fire.json --out thermal.csv
```

The same fields appear in WASM `thermal_metadata()`. The `fire` field
preserves the inputs, `gas_c` includes every integer minute from zero and
`exposed_h_w_m2_k` is 35 for parametric fires and 25 for nominal fires.
For parametric fires, `annex_a` gives the regime, Γ, uncorrected Γ_lim
(null under ventilation control), k (1 when inactive), effective heating
factor, limiting and ventilation times, expanded cooling time, analytical
gas peak, cooling rate magnitude, time to 20 °C and equation references.
Times are in minutes except `t_star_max_h` [h]. The gas returning to 20 °C
does not establish [section survival](validation/parametric_fire/README.md#full-fire-verdict).

Parametric duration is 1–480 min in the CLI and 15–480 min in WASM.
Nominal limits remain 1–1440 and 15–240 min respectively. WASM accepts
at most 40,401 nodes and 9,736,641 stored nodal temperatures, counting
minute zero. At 480 min the limit is 20,242 nodes. The CLI keeps its
1,000,000-node mesh limit.

## Parametric fire results

In **Modeling → Fire**, select the parametric curve and enter the four
[project inputs](#project-files). The preview, thermal map and resistance
views share the selected minute. A fractional event opens the first sample
at or after it. The analytical peak and return to ambient can lie beyond
the simulated interval.

For each nonzero action the core locates the first undershoot by linear
interpolation between minute samples. A later recovery leaves the verdict
unchanged.

| Result | Interpretation |
| --- | --- |
| `failed_heating` | First crossing at or before the analytical gas peak |
| `failed_cooling` | First crossing after the peak |
| `fire_not_completed` | Demand covered so far, but the end conditions have not been met |
| `survived` | Demand covered throughout the completed cycle |
| `indeterminate` | An unresolved sample prevents establishing the first crossing |

Completion requires the peak to have passed, the gas to have returned to
20 °C and all current nodal temperatures to be below 25 °C. The last
condition is Calcina's numerical approximation. Additional concrete strength
loss during cooling is omitted.

For the 500 °C method, `parametric_limits.numerical_only` flags O below
0.14 m½, insufficient width or a load beyond Table B.1(b). Use the next
tabulated load at or above qₜ,ᵈ. Above 800 MJ/m² the minimum width is
unavailable. No R class or numerical class threshold is assigned.

`bar_temperatures_c` contains current temperatures. The shear history's
`leg_temperatures` contains the governing temperatures at the stirrup
sampling points. Hot-rolled steel uses the current field. Cold-worked steel
and GFRP use the interpolated nodal maxima, as does the concrete cut-off.
The anchorage check against Tg uses the observed end histories separately.
See [thermal and mechanical sampling](thermal-solver.md#parametric-fire-and-cooling).

## Mechanical results

Use the [120-minute beam](examples/reinforced-120.json) to export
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

For steel under a parametric fire, the 500 °C isotherm and Annex D remain
available. EN 1992-1-2:2004 §4.2.1 Note 1 excludes the zone method.
Results and traces return `zones: null` and `zones_error: "zones_standard_fire_only"`.
Both zone columns stay empty in the CSV. Mechanical traces use the per-node
maximum over minute samples up to the requested minute, including it.

With at least
one longitudinal GFRP row the CSV reports nominal ACI sagging and hogging
moments and shear. The full ACI result contains `method: "aci"`, `actions`,
`flexure`, `shear`, `times`, `bar_temperatures_c` and `anchorage`.
The trace uses `aci` in sagging, hogging order. Missing `f_fb_mpa` on GFRP
stirrups leaves `shear` null and `shear_error` set to `missing_bend_strength`.
An active shear demand then makes the combined failure time indeterminate.

### Anchorage fields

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

### Mechanical comparisons

In the web app, open **Comparison** and duplicate the current project A
or load a compatible project B. B stays in memory until a new project opens
or the page reloads. Export B as a separate v4 file to keep it. Apply edits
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

The [comparison rules](validation/frp/README.md#mechanical-comparisons)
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
