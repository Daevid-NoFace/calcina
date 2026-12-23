import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { buildProject, initialState, isSavable, openProject, readInspection, setDim, switchTemplate, thermalProject, TEMPLATES, type BuilderState } from './builder'
import { addPin, followBars, type Pin } from './pins'
import { appendRow, complete, example, identified, placedBars, rowsOf, type Reinforcement } from './reinforcement'
import { initSync, inspect } from './wasm/calcina_wasm.js'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

function layout(s: BuilderState, reinforcement: Reinforcement) {
  const state = { ...s, mechanical: { ...s.mechanical, reinforcement } }
  const check = readInspection(inspect(buildProject(state), false))
  return { state, check, bars: placedBars(reinforcement, check.barPositions) }
}

it('accepts a newly added row with undefined material and saves it as steel', () => {
  const reinforcement = identified({ bottom: [{ n: 3, diameter_mm: 16, a_mm: 40, material: undefined }] })
  expect(complete({ reinforcement })).toBe(true)
  const { state, bars } = layout(initialState, reinforcement)
  expect(bars).toHaveLength(3)
  expect(JSON.parse(buildProject(state)).reinforcement.bottom[0].material).toEqual({ type: 'steel' })
})

it('adds distinct bottom layers without moving existing bars or changing their IDs', () => {
  const accepts = (r: Reinforcement) => layout(initialState, r).check.ok
  const first = appendRow({}, 'bottom', accepts)!
  const second = appendRow({ reinforcement: first }, 'bottom', accepts)!
  expect(appendRow({ reinforcement: second }, 'bottom', accepts, second.bottom![1])).toBeNull()
  const third = appendRow({ reinforcement: second }, 'bottom', accepts)!
  expect(first.bottom).toHaveLength(1)
  expect(rowsOf(third).slice(0, 2)).toEqual(rowsOf(second))
  expect(rowsOf(second)[0].id).toBe(rowsOf(first)[0].id)
  expect(second.bottom?.map(row => row.a_mm)).toEqual([40, 81])
  const { bars } = layout(initialState, third)
  expect(bars).toHaveLength(8)
  expect(new Set(bars.map(bar => bar.y)).size).toBe(3)
})

it('duplicates top GFRP with a fresh ID and respects the aggregate size', () => {
  const material = { type: 'gfrp' as const, f_fu_mpa: 1000, e_f_mpa: 50000 }
  const reinforcement = identified({ top: [{ n: 2, diameter_mm: 12, a_mm: 40, material }] })
  const mechanical = { reinforcement, materials: { max_aggregate_mm: 32 } }
  const accepts = (r: Reinforcement) => layout({ ...initialState, mechanical }, r).check.ok
  const next = appendRow(mechanical, 'top', accepts, reinforcement.top![0])!
  expect(next.top![1]).toMatchObject({ n: 2, diameter_mm: 12, a_mm: 89, material })
  expect(rowsOf(next)[1].id).not.toBe(rowsOf(next)[0].id)
})

it('keeps the existing layout when the new layer would clash with the opposite face', () => {
  const state = setDim(initialState, 'h', '130')
  const row = { n: 3, diameter_mm: 16, a_mm: 40 }
  const reinforcement = identified({ bottom: [row], top: [row] })
  const accepts = (r: Reinforcement) => layout(state, r).check.ok
  expect(accepts(reinforcement)).toBe(true)
  expect(appendRow({ reinforcement }, 'bottom', accepts)).toBeNull()
  expect(layout(state, reinforcement).bars).toHaveLength(6)
})

it('rejects unfinished GFRP properties even alongside an implicit steel row', () => {
  const row = { n: 3, diameter_mm: 16, a_mm: 40, material: undefined }
  const material = { type: 'gfrp' as const, f_fu_mpa: 1000, e_f_mpa: Number.NaN }
  expect(complete({ reinforcement: { bottom: [row], top: [{ ...row, material }] } })).toBe(false)
})

it.each(TEMPLATES)('fits an example on %s without changing thermal input or actions', template => {
  const s = { ...switchTemplate(initialState, template), mechanical: { actions: { v_ed_fi_kn: 35 } } }
  const r = example(s, candidate => layout(s, candidate).check.ok)!
  expect(r).toBeTruthy()
  const { state, bars } = layout(s, r)
  expect(bars.length).toBeGreaterThan(1)
  expect(thermalProject(state)).toBe(buildProject({ ...s, mechanical: undefined }))
  const json = buildProject(state)
  const opened = openProject(json, inspect)
  expect(opened.ok && buildProject(opened.state)).toBe(json)
  expect(JSON.parse(json).actions).toEqual(s.mechanical.actions)
  if (template === 'slab') {
    expect(bars[0].x).toBeCloseTo(40)
    expect(bars.filter(b => b.face === 'bottom').at(-1)?.x).toBeCloseTo(960)
    expect(bars.every(b => Math.abs(b.sampleX - 5) < 1e-8)).toBe(true)
  }
})

it('tries fewer bars on a narrow beam and declines an impossible example', () => {
  for (const width of ['85', '6']) {
    const s = setDim(initialState, 'b', width)
    const r = example(s, candidate => layout(s, candidate).check.ok)
    if (width === '6') expect(r).toBeNull()
    else expect(r?.bottom?.[0].n).toBeLessThan(3)
  }
})

it('reopens incompatible rows as drafts while the thermal project stays valid', () => {
  const s = setDim(initialState, 'b', '110')
  const row = { n: 3, diameter_mm: 16, a_mm: 40 }
  const { state, check } = layout(s, { bottom: [row] })
  expect(check.code).toBe('reinforcement_spacing')
  expect(check.params.path).toBe('reinforcement.bottom[0]')
  expect(isSavable(state)).toBe(true)
  const reopened = openProject(buildProject(state), inspect)
  expect(reopened.ok && buildProject(reopened.state)).toBe(buildProject(state))
  expect(readInspection(inspect(thermalProject(state), false)).ok).toBe(true)
  for (const n of [NaN, -1, 2.5, 2 ** 32]) {
    expect(isSavable({ ...s, mechanical: { reinforcement: { bottom: [{ ...row, n }] } } })).toBe(false)
  }
})

it('keeps exact relative positions, manual points and stable row identities', () => {
  const r = identified({ bottom: [40, 100].map(a_mm => ({ n: 3, a_mm, diameter_mm: 16 })) })
  const [, second] = rowsOf(r)
  const bars = layout(initialState, r).bars
  const manual = addPin([], 1, 2)
  const pins = bars.slice(3).reduce<Pin[]>((p, b) => addPin(p, b.sampleX, b.y, b), manual)
  expect(addPin(pins, 0, 0, bars[3])).toBe(pins)
  const change = (n: number) => layout(initialState, { bottom: [{ ...second.row, n, a_mm: 50 }] }).bars
  const updated = followBars(pins, change(5))
  expect(updated[0]).toEqual(manual[0])
  expect(updated.slice(1).map(p => p.bar?.index)).toEqual([0, 2, 4])
  expect(updated[1].y).toBeCloseTo(50)
  expect(followBars(updated, change(4)).map(p => p.num)).toEqual([1, 2, 4])
  expect(followBars(updated, change(1)).map(p => p.num)).toEqual([1, 3])
  expect(followBars(updated, bars.slice(0, 3))).toEqual(manual)
})

it('shares six slots across manual and bar points and evicts the oldest', () => {
  const { bars } = layout(initialState, { bottom: [{ n: 6, diameter_mm: 12, a_mm: 30 }] })
  const pins = bars.reduce<Pin[]>((p, b) => addPin(p, b.sampleX, b.y, b), addPin([], 10, 10))
  expect(pins.map(p => p.bar)).toEqual(bars)
  expect(new Set(pins.map(p => p.color)).size).toBe(6)
})
