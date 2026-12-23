# Thermal solver design

The transient 2D solver uses the finite element method on arbitrary sections,
with linear triangles (T3) and lumped mass. It uses implicit time stepping
(θ-method with backward Euler by default) and Picard/Newton iterations per step.
The 3D view animates an extrusion of the 2D result.

Sparse linear algebra uses `faer`.

- Moisture is modelled with the EN 1992-1-2 §3.3.2 specific-heat peak.
  Conductivity uses the EC2 lower limit by default (the National Annex
  chooses within the limits; Annex A is compatible with the lower limit).
- Exposed faces use h = 25 W/m²K (ISO 834), 50 W/m²K (hydrocarbon) or
  35 W/m²K (parametric fire). Unexposed faces use 4 W/m²K plus radiation (ε = 0.7), or
  9 W/m²K with radiation lumped in; Calcina uses the former. Emissivity ε = 0.7.
- The [ASTM E119 curve](validation/frp/README.md#astm-e119--pyro-37) uses
  linear interpolation in °C and stays at 1260 °C from 8 h onward.
  Calcina keeps the ISO 834 heat-transfer coefficients as a modelling
  assumption so that changing the curve changes only the gas temperature.
- Reinforcing bars are ignored thermally. T_max is stored per node, because
  cooling is irreversible for strength.
- Spalling is not modelled; the UI only shows a warning.
- The 1D solver in `thermal1d.rs` (M0) is finite differences with backward
  Euler and Thomas. On a uniform 1D grid that is identical to linear FEM with
  lumped mass.
