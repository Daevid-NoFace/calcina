import { projectV4 } from './projectV3'
import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { openProject, prettyProject, readInspection, solverProject, thermalProject } from './builder'
import { dropOutside, followBars } from './pins'
import { placedBars } from './reinforcement'
import { reportRows, type Trace } from './reportData'
import { comparisons, governing, type Check } from './resistance'
import { initSync, inspect, simulate } from './wasm/calcina_wasm.js'

it('opens the 120-minute beam between shear and bending failures', () => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
  const file = readFileSync(new URL('../../docs/examples/reinforced-120.json', import.meta.url), 'utf8')
  const original = readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8')
  const opened = openProject(file, inspect, 'es')
  if (!opened.ok || !opened.state.report) throw new Error('Expected the worked example with its report')
  const { state } = opened
  const report = opened.state.report
  expect(report).toMatchObject({
    identity: {
      project: 'Calcina · Worked Example',
      element: 'Reinforced concrete beam B-01',
      author: 'Calcina',
    },
    language: 'en',
    minute: 105,
    directions: 'auto',
    annexes: ['A', 'B', 'C', 'D', 'E', 'F'],
    methods: ['isotherm500', 'zones', 'shear'],
  })

  const input = solverProject(state)
  expect(JSON.parse(input)).toEqual({ ...projectV4(JSON.parse(original)), duration_min: 120 })
  const inspection = readInspection(inspect(input, false))
  const bars = placedBars(state.mechanical?.reinforcement, inspection.barPositions)
  const sim = simulate(thermalProject(state))
  try {
    const pins = dropOutside(followBars(report.pins, bars), sim)
    expect(pins.map((pin) => Boolean(pin.bar))).toEqual([false, true, true, true])
    expect(pins.map(({ x, y }) => [x, y])).toEqual(
      [
        [150, 250],
        [40, 40],
        [150, 40],
        [40, 460],
      ].map((pair) => pair.map((value) => expect.closeTo(value, 6))),
    )
    expect(JSON.parse(prettyProject({ ...state, report: { ...report, pins } }))).toEqual(projectV4(JSON.parse(file)))

    const check: Check = JSON.parse(sim.check(input))
    const { minute } = report
    const rows = reportRows(check, minute, report.directions, false)
    expect(rows).toMatchObject([
      {
        method: 'isotherm500',
        direction: 'sagging',
        comparison: {
          rating: 90,
          failure: { status: 'failed', minute: expect.closeTo(112.41616, 2) },
        },
      },
      {
        method: 'zones',
        direction: 'sagging',
        comparison: {
          rating: null,
          failure: { status: 'failed', minute: expect.closeTo(111.87102, 2) },
        },
      },
      {
        method: 'shear',
        comparison: { failure: { status: 'failed', minute: expect.closeTo(100.27797, 2) } },
      },
    ])
    expect(rows[0].comparison?.ratio).toBeLessThan(1)
    expect(rows[1].comparison?.ratio).toBeLessThan(1)
    expect(rows[2].comparison?.ratio).toBeGreaterThan(1)
    expect(governing(comparisons(check, minute))).toMatchObject({
      global: 'shear',
      instant: 'shear',
      partial: false,
    })

    const trace: Trace = JSON.parse(sim.trace(input, minute))
    for (const entries of [trace.isotherm500, trace.zones!, trace.shear.directions]) {
      expect(entries.find((entry) => entry.bending === 'sagging')?.steps.length).toBeGreaterThan(0)
    }
  } finally {
    sim.free()
  }
})
