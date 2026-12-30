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

**[Open Calcina](https://daevid-noface.github.io/calcina/)** · [What's new in v0.6.0](CHANGELOG.md) · [Validation](#validation)

[Try the hybrid beam](docs/examples/hybrid-astm.json) · [Compare variants](docs/reference.md#mechanical-comparisons) · [Reproduce a report](docs/reference.md#reproducible-reports)

![Temperature map and resistance curves of a beam during a 120-minute fire](docs/screenshots/demo.gif)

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
- The web app accepts up to 40 401 mesh nodes and 9 736 641 stored
  temperatures. At 480 minutes the limit is 20 242 nodes.
- ISO 834 and ASTM E119 heat the section for the selected duration.
  Choose **Modeling → Fire** for an EN 1991-1-2 Annex A fire with cooling.
  The web duration is 15–240 min for nominal fires and 15–480 min for parametric fires.
- Bars take the interpolated concrete temperature at their centres.
  The thermal mesh does not model heat conduction through reinforcement.
- Spalling is not modelled (the UI shows a warning only).

## Failure during cooling

Open the [parametric beam](docs/examples/parametric-beam.json) in the web app.
The gas peaks at 20 min. Bending resistance first falls below 7.6 kN·m at
22.65 min, reaches its minimum at 27 min and exceeds demand again at 32 min.
The first failure still governs. Select the failure marker to inspect the
first sample after the crossing, at 23 min.

On the thermal map, compare the dashed current 500 °C isotherm with the
permanent outline. Concrete that reached 500 °C stays excluded. The model
omits additional concrete strength loss during cooling. The zone method
and R ratings do not apply to this fire. See the [method limits](docs/reference.md#parametric-fire-results)
and [cooling benchmarks](docs/validation/parametric_fire/README.md#cooling-benchmarks).
A 208 °C discrepancy at a SAFIR corner remains unresolved.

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

See the [reference](docs/reference.md) for project files, report settings and
sharing, reproducible reports, mechanical results, anchorage fields and
mechanical comparisons.

## Development

Commands (fmt, clippy, test, `pnpm build`, `pnpm test`) and conventions are in
[AGENTS.md](AGENTS.md).

See [CONTRIBUTING.md](CONTRIBUTING.md) to report a discrepant result or send a
pull request.

## Predecessor

Calcina is the successor of **SCBEAM**, the author's 2021 undergraduate thesis
(Ingeniería Informática, CUJAE) on bending and shear checks of FRP-reinforced
concrete beams under fire.

[Nine regression tests](docs/validation/frp/README.md#scbeam-regressions)
cover the seven known SCBEAM calculation issues. Run them with
`cargo test -p calcina-core --test scbeam`. They require only Rust.

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE).
