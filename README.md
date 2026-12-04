# Pyrosec

Fire resistance analysis of reinforced concrete sections (steel and FRP),
with a transient thermal solver written in Rust.

> Work in progress — milestone M0 (toolchain + 1D thermal solver).

## Run the web app

Prerequisites: Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli`
exactly `0.2.130` (`cargo install wasm-bindgen-cli --version 0.2.130 --locked`),
Node 24 and pnpm.

```sh
cd web && pnpm install && pnpm dev
```

## Command-line use

```sh
cargo run --release -p pyrosec-cli -- --b 300 --h 600 --fire bottom,left,right --minutes 120 --out beam.csv
```

Lengths in mm, ISO 834 fire on the listed faces, unlisted faces at 20 °C
(`--adiabatic` for symmetry planes). Output: CSV of temperature and running
maximum per node (or per `--points "x,y;x,y"`) every `--every` minutes. See `--help`.

## Predecessor

Pyrosec is the successor of **SCBEAM**, the author's 2021 undergraduate thesis
(Ingeniería Informática, CUJAE) on bending and shear checks of FRP-reinforced
concrete beams under fire.

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE).