# Calcina UI refresh · Option C

The maintainer selected **C, the macOS-inspired workspace**. Start in pen.dev.
The [brief board](brief.pen) and [reference capture](calcina-c.png) belong
together. The board contains an annotated reference, not a component library.
P0 creates the editable library. Keep the two source files unchanged.

![Approved direction for B-01 at 105 min](calcina-c.png)

## Run the design work

| Order | Assignment | Ready when |
| --- | --- | --- |
| 1 | [P0 · Shared design](pen-prompts.md#p0) | The common file opens with a tested shell, components, tokens and a reference state. Each owner has a separate copy. |
| 2 | [P1 · Modeling](pen-prompts.md#p1), [P2 · Thermal](pen-prompts.md#p2), [P3 · Resistance](pen-prompts.md#p3), [P4 · Report](pen-prompts.md#p4) in parallel | Each owner hands back a file, named frames, screenshots, interactions and unresolved requests. |
| 3 | [P5 · Design review](pen-prompts.md#p5) | A single review identifies the frames to build, differences from C, and any open choices. |
| 4 | [Web work](web-prompts.md) after the maintainer chooses the frames | One owner prepares React integration, four owners update their areas, one review checks the complete journey. |

Use one conversation per active owner, or use the [parallel launch
prompt](pen-prompts.md#parallel-launch) once P0 finishes. Each prompt points
back to the common instructions. With fewer slots, batch the four independent
assignments. Avoid simultaneous writers to a file, including different frames
in one saved document.

## Design contract

The engineer should be able to inspect a bar, move through time, identify the
governing check and open the calculation without reconstructing the context.
Keep the four existing workspaces and one project. Preserve the current steel
workflow, including thermal-only work. The refresh precedes
[M4](../../ROADMAP.md#m4-frp-and-comparison-planned). Leave FRP, comparison, sweeps
and their report additions to PYRO-47 through PYRO-50. Do not mark those
tickets complete or add inactive navigation for them.

### Reading the mockup

The reference captures a 1360 × 838 window within a 1456 × 934 presentation.
Design the **inside** of the window. The desktop wallpaper, traffic lights,
outer window shadow and fixed zoom belong to the presentation. Calcina
remains a responsive React application. The reference illustrates one moment
in Resistance. Use the existing [screenshots](../../screenshots/) to recover
controls outside that view. Preserve open, save, copy link, language selection,
validation scope and printable output. The demo CSV action and read-only
summaries do not define new product requirements.

| Region | Purpose and behavior |
| --- | --- |
| Sidebar, about 220 px | Current workspace first. Contextual layers and bar temperatures below. Selection synchronizes with the drawing. Keep long lists scrollable and preserve focus when collapsed. |
| Toolbar, about 66 px | Element, fire and duration at left. In Resistance, switch between Conjunto / Sección / Curvas. Keep project actions, language and inspector reachable. Provide a sensible label for an unnamed project. |
| Central view, fluid | Actual section aspect ratio, legible dimensions, fixed temperature scale, selectable bars. Popovers avoid neighboring bars. Use fine dots only behind geometry. |
| Charts and time control | Give bending and shear independent units and the same time domain. Use one cursor time. Clicking a curve, stepping or dragging updates all views. Keep playback and the current minute visible when panels collapse. |
| Inspector, about 292 px | First failure for the run, then utilization **at the selected minute**, demand, capacity, margin or deficit and calculation detail. Label the 100% mark. Never infer pass or failure from a color or a capped bar alone. |
| Report | Keep the surrounding controls consistent with the app. Preserve the white A4 sheet, formulas, pagination and separate report language. Print only the document. |

### Shared visual choices

These are starting values based on C. P0 documents any adjustments for
legibility, contrast and available fonts. Subsequent agents reuse that set.

| Role | Starting value |
| --- | --- |
| Surfaces | White workspace, `#FAFBFD` drawing, `#F6F6F8` inspector. Slight tint behind the sidebar, with an opaque fallback. Hairline separators. Shadows only for raised controls and popovers. |
| Text | `#202124` primary, `#60616B` secondary. Use the system UI font for native controls where available. Use IBM Plex Sans as the pen.dev fallback and keep the [original wordmark](../../brand/README.md). Check Greek symbols, Ø, °C, ² and kN·m. |
| Hierarchy | 12–13 px metadata, 14 px controls, 15–17 px headings, about 32 px for first failure. Tabular figures, right-aligned quantities, localized decimals. Preserve units and per-metre slab notation. |
| Interaction | Blue `#007AFF` for curves and active accents. Use a darker fill such as `#0066CC` under white labels. Distinguish hover, pressed, selected, keyboard focus, disabled, busy and invalid. |
| Plots | Solid blue resistance, dotted teal `#008774` zones, dashed orange `#DE591F` demand. Give each a text label. Use a separate cursor and failure marker. Keep the existing Inferno scale fixed at 20–1200 °C. |
| Geometry | 4 px rhythm, 8–12 px between controls, 16–24 px between groups, 7–12 px control radii. Use strokes and spacing to group content. Avoid nested cards and decorative gradients. |
| Motion | Short panel transitions, instant numerical updates, visible focus, reduced-motion alternative. All hover details need keyboard and touch access. |

## Common evidence and acceptance

Open [reinforced-120.json](../../examples/reinforced-120.json). It stores an
English report at minute 105, one point and three tracked bars. The UI can be
Spanish independently. Compare the same bottom middle bar at (150, 40) mm.
The values below are rounded display checks from the existing WASM run.
Use real results in production. Never derive utilization from rounded labels.

| B-01 · 300 × 500 mm · ISO 834 on three faces | 90 min | 105 min |
| --- | ---: | ---: |
| Bottom middle bar | 411.4 °C | 457.3 °C |
| 500 °C depth on the vertical axis | 30.8 mm | 35.5 mm |
| Bending capacity · 500 °C | 82.05 kN·m | 66.81 kN·m |
| Bending capacity · zones | 81.62 kN·m | 66.34 kN·m |
| Shear capacity for 35.00 kN demand | 41.88 kN | 32.05 kN |
| Shear utilization | 83.6% | 109.2% |

**First failure stays at 100.28 min by shear.** At 105 min, the deficit is
2.95 kN. The 60 kN·m bending demand uses 89.8% of the isotherm resistance.
R90 applies only to bending by the 500 °C method. Zones are a numerical
comparison. See the [example regression](../../../web/src/reinforced120.test.ts).

- Check 1360 × 838, 1024 × 768 and 390 × 844. Collapse side panels before
  shrinking the drawing. At phone width, use accessible sheets or stacked
  controls, bending/shear tabs and local table scrolling. Keep the selected
  minute on view changes. These sizes are review cases, not hard breakpoints.
- Exercise both languages, keyboard-only selection, visible focus, long
  names, zoom and narrow screens. Include action names for icon controls.
  Aim for 4.5:1 normal text contrast and 3:1 functional marks and focus rings.
- Show an unreinforced project, invalid bar spacing, a pending calculation,
  failure to compute, no demand, missing samples and no failure by the end.
  Keep valid thermal work available. Never bridge unknown intervals, present
  stale data as current, or equate unavailable with zero.
- For an unresolved **visual** choice, present two or three targeted mockups
  and wait for selection before implementing it. The overarching C direction
  is already selected. Record proposals separately from approved decisions.
