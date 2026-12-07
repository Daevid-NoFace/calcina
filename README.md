<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/calcina-logo-dark.svg">
  <img alt="Calcina" src="docs/brand/calcina-logo-light.svg" width="320">
</picture>

# Calcina

Calcina (formerly Pyrosec) is a fire resistance analysis tool for reinforced concrete sections (steel and FRP),
with a transient thermal solver written in Rust.

## Try it

<https://daevid-noface.github.io/calcina/>

## What v0.1.0 does

- Rectangular concrete section; each face is exposed to the ISO 834 fire,
  at ambient temperature, or adiabatic.
- 2D transient FEM: linear triangles (T3), lumped mass, backward Euler, and
  Picard iterations for radiation and for the temperature-dependent
  properties of EN 1992-1-2:2004 §3.3 (including the moisture peak and the
  lower-limit conductivity).
- Web app (Spanish/English): heat map with isotherms from 100 to 1000 °C,
  temperature-time chart at up to 3 points, maximum temperature per node.
- Native CLI that writes the same results as CSV.

## Validation

| Case | Result |
| --- | --- |
| 1D semi-infinite solid, fixed surface temperature, vs erfc solution | max error 2.40 °C (31 nodes), 0.60 °C (61 nodes), convergence ratio 4.00 |
| Semi-infinite solid with convective boundary vs analytical (Incropera 6th ed. §5.7, case 3) | max error 1.57 °C |
| Steady 1D case with radiation vs hand calculation | 3.6e-4 °C |
| EN 1992-1-2:2004 Annex A slab 200 mm (Fig. A.2), 54 points to 240 min | max 9.7 °C, mean 2.9 °C |
| EN 1992-1-2:2004 Annex A beam 300×600 (Figs. A.7–A.8), 49 points at 60/90/120 min | max 23.8 °C, mean 7.0 °C |

Annex A acceptance rule: |ΔT| ≤ max(5 % of T_ref, 25 °C) at every point; all
points pass. The web heat map equals the core solve at every node and minute
(< 1e-3 °C), and the web point interpolation equals the CLI output
(< 2e-3 °C). Sources, digitization and refinement sensitivity:
[docs/validation/ec2_annex_a/README.md](docs/validation/ec2_annex_a/README.md).

## Limitations

- Rectangular sections only.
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

## Development

Commands (fmt, clippy, test, `pnpm build`, `pnpm test`) and conventions are in
[AGENTS.md](AGENTS.md).

## Predecessor

Calcina is the successor of **SCBEAM**, the author's 2021 undergraduate thesis
(Ingeniería Informática, CUJAE) on bending and shear checks of FRP-reinforced
concrete beams under fire.

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE).