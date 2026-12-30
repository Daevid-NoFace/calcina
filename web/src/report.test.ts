import { projectV4 } from './projectV3'
import { legSamples, reportRows, type Trace } from './reportData'
import type { Check } from './resistance'
import { resistanceCurves } from './resistanceCurves'
import { es } from './i18n/es'
import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { buildProject, openProject, prettyProject, readInspection, solverProject, thermalProject } from './builder'
import { followBars } from './pins'
import { placedBars } from './reinforcement'
import { readReport, reportDirections, type ReportFile } from './report'
import { decodeProject, encodeProject } from './share'
import { initSync, inspect, simulate } from './wasm/calcina_wasm.js'

beforeAll(() => { initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) }) })

const beam = JSON.parse(readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8'))
const identity = { project: 'Obra privada', author: 'Autor privado', element: 'Viga Ñ', notes: 'Primera línea\nSegunda línea' }
const settings: ReportFile = {
  identity, minute: 0, language: 'en', directions: 'both', annexes: ['B', 'F'], methods: ['zones'],
  pins: [
    { kind: 'point', x_mm: 100.125, y_mm: 74.2, color: 2, num: 3 },
    { kind: 'bar', face: 'bottom', row: 0, index: 1, color: 0, num: 7 },
  ],
}

function load(report: ReportFile = settings, project = beam) {
  const result = openProject(JSON.stringify({ ...project, report }), inspect, 'es')
  if (!result.ok || !result.state.report) throw new Error('Expected a report')
  return { ...result.state, report: result.state.report }
}

it('uses progressive defaults and respects explicit empty selections and zero minutes', () => {
  expect(readReport({}, 120, 'en')).toMatchObject({
    minute: 60, language: 'en', directions: 'auto', annexes: ['A', 'B', 'C', 'D', 'E'],
    methods: ['isotherm500', 'zones', 'shear'], pins: [],
  })
  expect(load({ minute: 500 }).report.minute).toBe(60)
  expect(load({ minute: 0, annexes: [], methods: [] }).report).toMatchObject({ minute: 0, annexes: [], methods: [] })
  expect(reportDirections('auto', 60)).toEqual(['sagging'])
  expect(reportDirections('auto', -60)).toEqual(['hogging'])
  for (const demand of [undefined, 0]) expect(reportDirections('auto', demand)).toEqual(['sagging', 'hogging'])
  expect(reportDirections('both', -60)).toEqual(['sagging', 'hogging'])
})

it('keeps identification in files only, including after a file and link round trip', async () => {
  const state = load()
  const file = prettyProject(state)
  expect(JSON.parse(file)).toEqual({ ...projectV4(beam), report: settings })
  const shared = await decodeProject(await encodeProject(file))
  const { identity: privateFields, ...publicFields } = settings
  expect(JSON.parse(shared)).toEqual({ ...projectV4(beam), report: publicFields })
  for (const value of Object.values(privateFields!)) expect(shared).not.toContain(JSON.stringify(value))
  expect(await encodeProject(buildProject(load({ ...settings, identity: { author: 'Another author' } })))).toBe(await encodeProject(file))
  const opened = openProject(shared, inspect, 'es')
  expect(opened.ok && opened.state.report).toMatchObject({ language: 'en', minute: 0, identity: undefined })
  expect(solverProject(state)).toBe(solverProject(load({})))
  expect(thermalProject(state)).toBe(thermalProject(load({})))
  expect(JSON.parse(solverProject(state))).not.toHaveProperty('report')
  expect(JSON.parse(thermalProject(state))).not.toHaveProperty('report')
})

it('rebinds pins to WASM coordinates after reloading and follows the exact relative bar position', () => {
  const state = load()
  const steel = state.mechanical!.reinforcement!
  const layout = (n: number) => {
    const reinforcement = { ...steel, bottom: [{ ...steel.bottom![0], n }] }
    const input = { ...state, mechanical: { ...state.mechanical, reinforcement } }
    const inspection = readInspection(inspect(solverProject(input), false))
    const pins = followBars(state.report.pins, placedBars(reinforcement, inspection.barPositions))
    return { ...input, report: { ...state.report, pins } }
  }
  expect(JSON.parse(prettyProject(layout(3))).report).toEqual(settings)
  const moved = layout(5)
  expect(moved.report.pins[1]).toMatchObject({ color: 0, num: 7, bar: { index: 2 }, x: expect.closeTo(150, 10), y: expect.closeTo(40, 10) })
  expect(JSON.parse(prettyProject(moved)).report.pins[1].index).toBe(2)
  expect(layout(4).report.pins.map(p => p.num)).toEqual([3])
  const draft = load(settings, { ...beam, section: { rect: { b: 140, h: 500 } } })
  expect(JSON.parse(prettyProject(draft)).report).toEqual(settings)
  const row = draft.mechanical!.reinforcement!.bottom![0]
  // Editing a draft can move a bar before a valid mesh or layout exists.
  row.n = 5
  expect(JSON.parse(prettyProject(draft)).report.pins[1].index).toBe(2)
  row.n = 4
  expect(JSON.parse(prettyProject(draft)).report.pins).toHaveLength(1)
})

it('rejects malformed report keys, types, duplicated slots and v1 extensions through WASM', () => {
  for (const report of [{ language: 'fr' }, { minute: -1 }, { minute: 1.5 }, { result: 1 },
    { annexes: ['G'] }, { methods: ['unknown'] }, { directions: 'hogging' },
    { pins: [...settings.pins!, { ...settings.pins![0], num: 8 }] }, { identity: { notes: 1 } }]) {
    expect(openProject(JSON.stringify({ ...beam, report }), inspect)).toMatchObject({ ok: false, code: 'json' })
  }
  const { section, duration_min, fire } = beam
  expect(openProject(JSON.stringify({ version: 1, section, duration_min, fire, report: {} }), inspect)).toMatchObject({ ok: false, code: 'json' })
})

it.each([60, -60, 0, undefined])('reports only applicable checks for moment %s', m => {
  const input = JSON.stringify({ ...beam, actions: m == null ? undefined : { m_ed_fi_knm: m, v_ed_fi_kn: 35 } })
  const sim = simulate(input)
  try {
    const check: Check = JSON.parse(sim.check(input))
    const trace: Trace = JSON.parse(sim.trace(input, 45))
    const auto = reportRows(check, 45, 'auto', false)
    const both = reportRows(check, 45, 'both', false)
    expect(auto).toHaveLength(m ? 3 : 5)
    expect(both).toHaveLength(5)
    expect(both.filter(row => row.comparison)).toEqual(auto.filter(row => row.comparison))
    expect(both.filter(row => row.comparison)).toHaveLength(m ? 3 : m === 0 ? 1 : 0)
    if (m) {
      expect(auto[0].direction).toBe(m > 0 ? 'sagging' : 'hogging')
      expect(auto[0].comparison?.ratio).toBe(Math.abs(m / auto[0].capacity!))
    }
    const samples = legSamples(trace)
    expect(samples).toHaveLength(m ? 2 : 4)
    for (const sample of samples) {
      expect(sample.temperature).toBe(check.shear.points[45].leg_temperatures[sample.bending]?.[sample.leg! - 1])
      expect(sample.x).toBeGreaterThan(0)
      expect(sample.y).toBeGreaterThan(0)
    }
    expect(check.bar_temperatures_c[45]).toHaveLength(5)
    expect(JSON.parse(sim.thermal_metadata())).toMatchObject({ node_count: 1581, triangle_count: 3000 })
  } finally {
    sim.free()
  }
})

it('preserves gaps, zero resistance and unaffected results in slab units', () => {
  const input = JSON.stringify({ ...beam, section: { slab: { h: 200 } }, reinforcement: { bottom: beam.reinforcement.bottom } })
  const sim = simulate(input)
  try {
    const check: Check = JSON.parse(sim.check(input))
    check.isotherm500.points[15].sagging = { status: 'indeterminate' }
    check.zones!.points[15].sagging = { status: 'no_effective_concrete' }
    const [iso, zones, shear] = reportRows(check, 15, 'auto', true)
    expect(iso).toMatchObject({ capacity: null, unit: 'kN·m/m', comparison: { ratio: null } })
    expect(zones).toMatchObject({ capacity: 0, comparison: { ratio: Infinity } })
    expect(shear.unit).toBe('kN/m')
    expect(shear.capacity).toBeGreaterThan(0)
    const curves = resistanceCurves(check, 'auto', es.results)
    expect(curves.gaps).toBe(true)
    expect(curves.flex[0].values[15]).toBeNull()
    expect(curves.flex[1].values[15]).toBe(0)
    expect(curves.force[0].values).toHaveLength(61)
  } finally {
    sim.free()
  }
})
