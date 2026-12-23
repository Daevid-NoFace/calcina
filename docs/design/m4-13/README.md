# M4.13 · Reinforcement and comparison mockups

**Selected direction · C for both workspaces.** The maintainer chose editing
on the section and comparing the two details at the same scale. The project
keeps its [existing shell](../option-c/README.md). Comparison sits between
Resistance and Report. Its three views are Variants A/B, Models and Sweep.

[Editable pen.dev document](alternatives.pen) · Page `page`. The C frames
start at the canvas origin. The other proposals sit to their right. These
are static design references for PYRO-48 and PYRO-49. The [CLI and WASM
contract](../../../README.md#mechanical-results) supplies the numbers.

## Selected frames

Each link opens the 1× PNG exported from the named frame. Desktop is
1360 × 838, tablet 1024 × 768 and phone 390 × 844.

| Frame | Review task | Viewport |
| --- | --- | --- |
| [C1 · Row editor](AXURH.png) | Select the lower GFRP row and inspect its material, geometry and model. | Desktop |
| [C5 · Stirrups](saXph.png) | Identify missing bend strength and a separate anchorage warning. | Desktop |
| [C10 · End fields](oeNwL.png) | Review field coverage and the first observed glass transition. | Phone |
| [C7 · Row sheet](U0LdN.png) | Edit the selected row while keeping the relevant section detail visible. | Phone |
| [C6 · Open B](LFf18.png) | Reject a different fire curve without replacing the open project. | Tablet |
| [C12 · Edit B](Qjk5W.png) | Compare the original and draft bar positions before applying the edit to B. | Tablet |
| [C2 · Variants](PqD2f.png) | Relate the change in axis distance to the curves, signed differences and first failure. | Desktop |
| [C8 · Variants](S8dz75.png) | Keep both sections, the selected minute and the active difference in view. | Phone |
| [C3 · Models](PpTrn.png) | Inspect the same bar under Bisby and Saafi and identify the governing check. | Desktop |
| [C11 · Models](xvs9y.png) | Read the two governing checks in English and open factors or differences. | Phone |
| [C4 · Sweep](C82XPF.png) | Select the 55 mm sample and inspect the change from bending to shear. | Desktop |
| [C9 · Sweep](zKj8S.png) | Select a sample from the plot or the compact table. | Phone |

## Interaction notes

### Reinforcement · PYRO-48

- Selecting a bar, a row label or the stirrup opens its editor. The leader
  and selection ring tie the controls to the section. Keep a keyboard-accessible
  element list for overlapping rows. Apply updates the selected element.
  Cancel restores its previous values. Return focus to the trigger.
- Keep steel as the default for migrated v1/v2 projects. Each row and the
  stirrups have their own material. Show the design strength at 20 °C,
  modulus and model for GFRP. Display the modulus in GPa and store
  `e_f_mpa` in MPa. A displayed 50 GPa corresponds to 50 000 MPa.
  A longitudinal GFRP row also has optional `t_g_c`. Stirrup bend strength
  is `stirrups.f_fb_mpa`. Never infer it from straight-bar strength.
- Keep project v3 fire and material data on save and reopen. A missing
  bend strength leaves bending available. Display the shear reason and,
  with positive shear demand, an indeterminate combined failure time.
  Steel longitudinal bars with GFRP stirrups alone have no supported
  mechanical method. Keep the thermal result available.
- The secondary **Cargar campos JSON** action takes the separate start
  and end histories from M4.12. Missing frames stay unknown. Report the
  first observed reach of Tg for each GFRP row, even across gaps. This
  warning is independent of bond capacity and mechanical failure.

### Comparison · PYRO-49

- A is the open project. Duplicate A or open a project file to populate B.
  B has its own mechanical draft. Keep its changes out of A. Compare
  section geometry, normalized exposure on every face, fire and duration
  before displaying results. An incompatible file should identify the
  differing fields. A face count alone cannot establish compatibility.
- Show cropped details at equal scale with A as a circle and B as a diamond
  on the curves. The orange dashed line represents the action. Select
  sagging, hogging or shear. Keep the minute in sync across the plot,
  table and timeline. On phones, **Ver todas las diferencias** opens
  the complete table. Preserve negative moment signs.
- Use the core's B − A differences before rounding. Different actions are
  allowed. Show separate demands if they differ. Only show a failure-time
  difference for matching actions and two established failures. Distinguish
  missing demand, survival through the final minute and an unknown time.
- Models applies Bisby to every GFRP row and stirrup in A and Saafi to
  every GFRP row and stirrup in B. Keep the original mixed choices intact.
- Sweep sends explicit ordered values, either entered as a list or generated
  from an interval. Choose a face and row for axis distance, diameter, count
  or GFRP strength. Concrete strength is global. Translate one-based row
  labels to zero-based indices. Preserve the axis when varying diameter.
  Retain invalid samples with a reason and a gap in the plot. A sweep
  without actions has no failure time.
- Keep the controls usable with keyboard and touch. Provide a text or
  table equivalent for plot selections and 44 px touch targets on phones.
  Keep the active point visible as the sheet opens. Both UI languages
  use the same stored values and units.

## Reproduce the displayed values

Use [hybrid-astm.json](../../examples/hybrid-astm.json) with
`actions = {"m_ed_fi_knm":150,"v_ed_fi_kn":75}`. H-01 is a display name.
The example file itself omits actions. Run M4.12 at `ee3eaf7` with the
default 10 mm mesh, ASTM E119 on three faces and 60 min duration.
The history has 1 581 nodes and 61 frames. All curves use the same solve.

| View | A | B | First failure B − A |
| --- | --- | --- | --- |
| Variants | 40 mm axis, bending at 23.86 min | 50 mm axis, bending at 31.68 min | +7.82 min |
| Models | Bisby, shear at 32.76 min | Saafi, bending at 23.86 min | −8.90 min |

In Variants, change only `reinforcement.bottom[0].a_mm` in B. At 30 min
the signed differences are +48.99 kN·m in sagging, −0.48 kN·m in hogging
and +0.0027 kN in shear. The extra decimals distinguish close values.
In Models, the first lower bar is at 256.2 °C. For the factor readout,
trace each model at the same minute and bar. The pair supplies the
curves and failure times.

Sweep the original project's first lower row from 20 to 80 mm in 5 mm
steps. Shear governs from the 55 mm sample onward. The largest of the
13 observed times is 33.16 min at 55 mm. This discrete maximum does not
establish a continuous optimum.

C5 and C10 illustrate an additional test case. Remove `f_fb_mpa` for C5.
Supply a start array of 61 gaps with only minute 43 set to a uniform
125 °C field. Omit the other end. The row reaches its 110 °C Tg at that
observation. C6 uses an illustrative B file with ISO 834 instead of ASTM E119.

## Other proposals reviewed

| Direction | Editor | Comparison |
| --- | --- | --- |
| A · Contextual inspector | [Selected row](H4kLjG.png) | [Single plot and time summary](M9g4KW.png) |
| B · Table | [Inline row properties](JzRfP.png) | [Parallel plots and minute differences](uLo6D.png) |
