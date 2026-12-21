# pen.dev assignments

Run **P0 first**, then **P1–P4 in parallel**, then **P5**. Each block below
is a complete launch prompt from the Calcina repository. The short names
identify assignments in this brief, not Plane tickets.

## Shared instructions

1. Follow `AGENTS.md` and local preferences. Read the [design contract](README.md)
   and inspect [option C](calcina-c.png). Use the `pen-dev:pen-dev` skill and
   the **pen-dev** MCP for this conversation. Stay in design. Leave React,
   Rust, project data, Git history, Plane and the roadmap unchanged.
2. Resolve paths from the repository root. All design files below are siblings
   in `docs/design/option-c/`. Check `get_app_state`. Reuse the target editor
   when open, otherwise use `open_editor` with the absolute path of your
   **existing** copy. Confirm the file before any mutation. If your copy is
   missing, request the P0 handoff and prepare the state inventory meanwhile.
   Never start an empty substitute, modify the reference or write another lane.
3. Keep the editor open. Read the skill's schema and execute references. Use
   `execute` with the returned file path, inspect the actual page, variables,
   reusable IDs and selection first. This board uses pages. Pass the discovered
   page ID to `FindEmptySpace` and insert screen frames on that page.
   Use normal frames and text for annotations. No browser nodes are available.
4. Put reusable components above screens. Use instances and named overrides,
   flex layout, explicit text fills, bounded wrapping and human-readable names.
   Mark each working root as a placeholder, finish it, clear the flag and
   verify it before moving on. Keep each screen a separate clipped frame.
   Re-read before edits. Repair existing nodes in place. If an operation
   fails, use its edit ID and targeted edits.
5. In P1–P4, keep the shared variables and component definitions unchanged.
   Reuse local instances. Components in separate copies do not synchronize.
   Send proposed shared changes to P0. Record the base revision in your
   handoff. If the base changes, reconcile only the agreed differences.
   Never merge raw .pen JSON or assume IDs resolve across documents.
6. Design ES first. Include long EN labels, narrow layouts and your assigned
   states. Use visible examples for hover, focus and errors. Explain
   interactions that a still image cannot demonstrate. Use the real example
   and screenshots for thermal fields and curves. Label any illustrative data.
   Avoid AI-generated scientific output. Keep components and labels editable.
7. Check every section with `Get` bounds and `ctx.problems`, then
   `TakeScreenshot` at overview and detail. Inspect alignment, clipping, focus,
   contrast, units and collisions. Confirm the saved file. Return the handoff
   below in chat. Do not edit the common Markdown files.

## Handoff

| Item | Include |
| --- | --- |
| Source | Assignment, saved file path, base revision, frame names and IDs within that file |
| Evidence | Screenshots at the three review sizes, language and state demonstrated, observed bounds issues or remaining gaps |
| Behavior | Trigger, visible change, keyboard/touch equivalent, state retained across views |
| Dependencies | Shared component requests, exact ES/EN labels, integration owner and unresolved choices |
| Decision | Distinguish approved reference, new proposal and open question. Never self-approve a new direction. |

## P0

```text
Use $pen-dev:pen-dev. Own P0, the shared design for Calcina option C.
Read docs/design/option-c/README.md and the shared instructions and handoff
in docs/design/option-c/pen-prompts.md. Work in that directory.

Create base.pen by copying brief.pen without overwriting an existing file.
If base.pen exists, inspect and resume it. Keep calcina-c.png beside it.
Open base.pen in pen.dev. Preserve the brief and add an editable foundation.

Define semantic variables for surfaces, type, spacing, focus, selection,
danger and chart series. Build reusable sidebar rows, toolbar and segmented
views, labeled numeric fields with units, layer toggles, result rows, chart
legends, timeline, inspector, empty and error states. Document variants.
Provide named slots for navigation details, workspace controls, drawing,
plots, time controls and inspector. Give the shared thermal view a stable
slot so P2 and P3 can work independently. Show how that slot collapses.

Compose one editable B-01 Resistance reference at 105 min and compact
shells at the other two review sizes. Keep the data layer separate from
editable UI. The approved capture is a reference, never a flattened screen.
Check keyboard focus, contrast and long translations. Publish component
names, slot sizes, variable names, saved base revision and screenshots.

After verifying the saved base, make four complete sibling copies named
modeling.pen, thermal.pen, resistance.pen and report.pen. Preserve relative
assets. Never overwrite another owner's work. Verify the fresh copies match
the saved base, identify any older copies, then return the P0 handoff.
Stop before the four workspace assignments.
```

## Parallel launch

Optional alternative to opening four conversations yourself. Run once after
P0. Keep one coordinator and one writer per copy.

```text
Coordinate the Calcina design pass in docs/design/option-c/. Read README.md
and pen-prompts.md there. Check the P0 handoff and the four saved copies.
Use $pen-dev:pen-dev. Delegate P1, P2, P3 and P4 to separate agents in
parallel, within available slots. Give each its exact prompt, the P0
revision, the shared instructions and only its own absolute .pen path.
If a copy is missing or stale, keep the unaffected owners running.

Verify each agent can reach its own pen.dev editor. If editor access is
shared or limited to this conversation, keep screen planning and inspection
parallel and serialize canvas edits here, one file at a time. Never let
two writers change one file. Track shared requests for P0. Collect the four
handoffs and perform P5 read-only once all four are ready. Return the review
and choices to the maintainer. Leave implementation, Git and Plane untouched.
```

## P1

```text
Use $pen-dev:pen-dev. Own P1 Modeling in docs/design/option-c/modeling.pen.
Read docs/design/option-c/README.md and follow the shared instructions and
handoff in docs/design/option-c/pen-prompts.md. Use only your P0 copy.

Design the path from an empty beam to B-01. Use docs/screenshots/builder.png
and the behavior of SectionPanel and MechanicalEditor. Show template choice,
dimension editing on the scaled drawing and via fields, exposure per edge,
mesh visibility, reinforcement rows, stirrups, materials and actions. Put
the relevant properties beside the drawing. Keep actions easy to reach.

Show how selecting a bar selects its row and the reverse. Include invalid
spacing, the last valid drawing, draft recovery and an accessible path back
to the field. Demonstrate why a mechanical error can leave thermal work
available. Check a T section or slab as well as B-01. Reserve flexible
columns for later material choices without adding M4 controls.

Name frames P1 / Modeling / size / state / language. Return the handoff,
including keyboard and touch alternatives for drawing edits. No code.
```

## P2

```text
Use $pen-dev:pen-dev. Own P2 Thermal in docs/design/option-c/thermal.pen.
Read docs/design/option-c/README.md and follow the shared instructions and
handoff in docs/design/option-c/pen-prompts.md. Use only your P0 copy.

Design the shared thermal view used by Thermal and Resistance. Inspect
docs/screenshots/results.png and the current MapPanel, HeatMap and TtChart.
Show the fixed Inferno legend, layers, dimension labels, tracking by point
and bar, coordinate entry, temperature history and a single time control.
Distinguish a selected bar from a tracked point. Preserve the six-slot rule.

Show B-01 at 90 and 105 min with bottom bar 2 selected, a thermal-only
section and the states before the 500 °C isotherm appears and while a run
is pending. Check an edge bar and a nonrectangular outline for collisions.
Keep the point marker, popover and neighboring bars legible.

Name frames P2 / Thermal / size / state / language. Return the handoff and
the map bounds, layer options and event meanings needed by P3. Flag any
change to the P0 slot. Never edit resistance.pen or the base. No code.
```

## P3

```text
Use $pen-dev:pen-dev. Own P3 Resistance in docs/design/option-c/resistance.pen.
Read docs/design/option-c/README.md and follow the shared instructions and
handoff in docs/design/option-c/pen-prompts.md. Use only your P0 copy.

Start from P0's B-01 reference and docs/screenshots/resistance.png. Use the
shared thermal slot. Design Conjunto, Sección and Curvas, inspector collapse,
the bending-direction selector, detailed comparison table, phone tabs and
the link to the selected minute in the report. Keep time domains aligned,
units independent and nearly overlapping curves individually readable.

Show 90 and 105 min. Keep first failure separate from current utilization.
Show the 100% threshold, margin becoming a deficit and the scope of R90.
Include no reinforcement, no applied demand, partial results with a gap,
and no failure within the simulated duration. Explain how each changes
the inspector. Preserve the numerical status of the zone comparison.

Name frames P3 / Resistance / size / state / language. Return the handoff,
including shared map requests for P2 and the report transition for P4.
No code.
```

## P4

```text
Use $pen-dev:pen-dev. Own P4 Report in docs/design/option-c/report.pen.
Read docs/design/option-c/README.md and follow the shared instructions and
handoff in docs/design/option-c/pen-prompts.md. Use only your P0 copy.

Inspect docs/screenshots/report.png and worked.png in the same folder.
Design the transition from B-01 Resistance at 105 min into the executive
summary and worked calculation. Separate the configuration inspector from
the printable page. Show independent ES/EN report language, six annex
choices, method and direction options, preview, page count and print.

Include thermal-only and invalid reinforcement states, a long table across
pages and a worked equation with its clause and units. Preserve readable
A4 portrait output without app chrome. Illustrate how a phone user reads
the result without shrinking the entire desktop workspace.

Name frames P4 / Report / size / state / language. Return the handoff and
print-specific checks, including where page breaks must be avoided. No code.
```

## P5

```text
Use $pen-dev:pen-dev. Own P5, the read-only design review. Read
docs/design/option-c/README.md and docs/design/option-c/pen-prompts.md.
Inspect base.pen, modeling.pen, thermal.pen, resistance.pen and report.pen
in that directory, using the four handoffs. Do not edit any design or code.

Review the same project from modeling through thermal tracking, resistance
and report. Compare the 90 and 105 min states, sidebar, chart conventions,
shared map slot, focus, errors, mobile layouts, ES/EN and A4. Confirm file
and node IDs before citing them. Distinguish tested details from estimates.

Return one table of candidate frames per workspace and size, their file
paths and IDs, base revision, visual differences, severity, owner and
specific fix. Separate blockers from refinements. Where a visual choice
remains open, present two or three focused alternatives. Ask the maintainer
to choose the frames for React. Do not start implementation or merge files.
```
