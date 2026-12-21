# React assignments after design review

Run these **only after the maintainer selects the pen.dev frames**. Keep the
P5 handoff with the decision. Start W0, then W1–W4 in parallel on the same
baseline. W0 resumes for integration. W5 reviews the integrated result.

## Shared instructions

- Read `AGENTS.md`, local preferences and the [brief](README.md). Check Git
  status and current code before editing. Use the codebase-memory graph for
  discovery. Preserve other work. No commits, pushes, PRs or ticket changes.
- Confirm the approved file and frame IDs in the handoff. Inspect the frames
  and screenshots using `pen-dev:pen-dev` in read-only mode. Resolve visual
  gaps with targeted mockups before coding them. Never transplant the demo
  HTML, its precomputed data or a rendered screenshot into the app.
- Preserve the React, Tailwind, WASM and Worker architecture. Leave solver
  logic, cache keys, project formats, URL semantics, engineering methods and
  dependencies unchanged. Keep one selected minute and one set of pins.
  Supply ES and EN text together. Use the existing formatting and units.
- Paths below start at `web/src/`. One writer per file. New area-local
  components, scoped styles and focused tests belong to that area. Keep
  shared files with W0. If a change crosses a boundary, send the owner a
  request with the call site, proposed signature, strings and expected
  behavior. Continue independent work. Leave the other owner's files alone.
- From `web/`, use focused Vitest runs for the affected behavior and inspect
  desktop, tablet and phone layouts in the browser. W0 coordinates WASM
  generation and the integrated build. Avoid concurrent builds into one
  output directory. Return files changed, frame references, actual checks,
  screenshots, ES/EN changes, integration needs and remaining risks.

## Ownership and dependencies

| Owner | Exclusive write scope | Contract with neighbors |
| --- | --- | --- |
| W0 | `App.tsx`, `ProjectBar.tsx`, `index.css`, `i18n/`, shared UI and layout contracts | `Lab` keeps project, workspace, `report.minute`, `report.pins`, checks and trace. W0 publishes shared props and translation keys before parallel work. |
| W1 | `SectionPanel.tsx`, `MechanicalEditor.tsx` | Preserve W0's row selection, draft validation, message and project-action plumbing. |
| W2 | `MapPanel.tsx`, `HeatMap.tsx`, `TtChart.tsx` | `MapPanel` hosts `ResistancePanel` today. W2 owns the mount point, map, overlays, tracking and playback. Forward `minute` and `seek` through the agreed boundary. |
| W3 | `ResistancePanel.tsx` including `Plot` | `ReportPanel` imports `Plot` too. Keep its API and print behavior compatible. W3 owns the curves, results and comparison UI. |
| W4 | `ReportPanel.tsx`, `ReportInspector.tsx`, report annex presentation, `report.css`, `reportPages.css`, `derivation.css` | Reuse the shared plot, preserve independent document language and print layout. Ask W3 for plot changes. |
| W5 | Read-only review | Report regressions with reproduction steps and route each to its owner. |

## W0

```text
Own Calcina W0, shared shell and integration. Read
docs/design/option-c/README.md and docs/design/option-c/web-prompts.md.
Follow the shared rules and ownership table. Confirm selected P5 frames.

First pass: implement the responsive shell, navigation, project controls,
design tokens and shared controls. Keep the four workspaces usable. Publish
the slot and prop contracts for map, inspector, chart area, time control,
report navigation and compact views. Preserve Lab's state ownership and the
existing component interfaces while the four areas migrate. Prepare the
shared ES/EN keys, including accessible names. Confirm the baseline builds,
then send W1–W4 the exact interfaces, screenshots and check results.

Integration pass after their handoffs: reconcile the approved requests in
your files, verify the real B-01 journey and run pnpm lint, pnpm test and
pnpm build from web/. Report any failure exactly. Leave room for W5 review.
```

## W1

```text
Own Calcina W1 Modeling. Read docs/design/option-c/README.md and
docs/design/option-c/web-prompts.md. Follow the shared rules and W1 file
boundary. Implement the selected P1 frames with W0 controls and translations.
Keep template and exposure behavior, synchronized dimensions, drawing/table
selection, material and action editing, mesh controls and draft recovery.
Test keyboard and touch edits, invalid spacing and the empty model. Verify
that changing reinforcement alone does not queue a fresh thermal solve.
Run the relevant builder, reinforcement and MechanicalEditor tests. Return
the shared handoff with before/after screenshots.
```

## W2

```text
Own Calcina W2 Thermal. Read docs/design/option-c/README.md and
docs/design/option-c/web-prompts.md. Follow the shared rules and W2 file
boundary. Implement the selected P2 frames and agreed P3 mounting point.
Preserve aspect ratio, fixed legend, interpolated temperatures, exposure,
overlay toggles, independent tracking and time history. Keep one playback
control, stop playback when hidden and preserve seek across views. Check
resize after collapsing each panel and after returning from Report. Test
six tracking slots, edge popovers, an empty isotherm and a T section.
Run relevant field, isotherms, pins and tt tests. Return the shared handoff.
```

## W3

```text
Own Calcina W3 Resistance. Read docs/design/option-c/README.md and
docs/design/option-c/web-prompts.md. Follow the shared rules and W3 file
boundary. Implement the selected P3 plots, inspector content, table and
phone tabs using W0 slots and W2 seek. Reuse governing and comparison
results. Keep Plot compatible with ReportPanel. Changing displayed bending
direction must leave the demand check intact. Check both signs, slab units,
unknown intervals, no demand and the 90-to-105-minute transition. Verify
print legibility with W4. Run resistance and reinforced120 tests. Return
the shared handoff with an explicit Plot compatibility check.
```

## W4

```text
Own Calcina W4 Report. Read docs/design/option-c/README.md and
docs/design/option-c/web-prompts.md. Follow the shared rules and W4 file
boundary. Implement the selected P4 inspector, executive summary, annex
controls and A4 views. Preserve the selected minute, trace, formulas,
independent report language, six annexes and page numbering. Confirm
thermal-only, invalid reinforcement and long-table output. Inspect print
preview in ES and EN for missing rows, clipped math or app controls.
Run report, paginateReport and DerivationAnnex tests. Return the shared
handoff with page captures and any Plot requests for W3.
```

## W5

```text
Review the integrated Calcina option C refresh, read-only. Read
docs/design/option-c/README.md and docs/design/option-c/web-prompts.md.
Compare the app with selected P5 frames at 1360 × 838, 1024 × 768 and
390 × 844. Follow B-01 from open to selection, minute 90, minute 105,
report, save, reopen and share-link round trip. Check project data and
pin retention, including the intentional exclusion of identity from links.
Exercise keyboard focus, touch, ES/EN, reduced motion, invalid inputs,
unavailable results and print. Check W0's recorded lint, test and build
results. Distinguish observed failures from untested risks. Return issues
ordered by impact, each with a reproduction, expected and actual behavior,
evidence, owning file and responsible agent. Do not edit files or tickets.
```
