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

## Parametric fire and cooling

For a parametric exposure, each triangle uses conductivity at the mean
of its three nodal peak temperatures. Each Picard trial includes its own
temperature in that maximum. Only a converged step updates the history.

Let `T` be the current temperature and `M` the nodal maximum. The
first-heating table `H_wet` integrates ρ·cp for the specified moisture
[J/m³]. The dry table `E_dry` integrates only the zero-moisture specific
heat [J/kg]. Both start at 20 °C and use §3.3.2(2). Energy per unit
volume [J/m³] is

```
H(T, M) = H_wet(M) − ρ(M) · [E_dry(M) − E_dry(T)]
```

The capacity is the secant of this energy over the step. Cooling and
reheating below `M` exchange only sensible heat at the density reached
at `M`. A step crossing `M` uses that density up to the old maximum and
the first-heating table above it. This consumes the moisture peak only
once and keeps density loss irreversible.

These are [modelling assumptions](validation/parametric_fire/README.md#material-behaviour-on-cooling).
ISO 834 and ASTM E119 retain their original property evaluation.

The thermal solver updates its history at each converged step (30 s by
default). Mechanics and the damage overlay use the stored whole-minute
frames instead. For each node take the maximum from minute zero through
the selected minute, then interpolate this field at a bar or stirrup or
extract its 500 °C contour. A maximum of already interpolated temperatures
can be lower because neighbouring nodes can peak at different times.
The [sampling study](validation/parametric_fire/README.md#strength-on-cooling)
quantifies this difference in temporal resolution.

The gas history contains whole-minute samples. The analytical peak and
return to 20 °C come directly from the Annex A trace. The gas can already
be at ambient while heat still diffuses into the section. The
[mechanical verdict](reference.md#parametric-fire-results) therefore also
checks the current nodal field at the end of the run.
