import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { initialState, projectToState, solverProject } from './builder'
import {
  capacity,
  csv,
  delta,
  demand,
  differences,
  modelInput,
  promote,
  sweepValues,
  timeLabel,
  type Pair,
  type Sample,
} from './comparison'

beforeAll(() => initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) }))
const base = projectToState(readFileSync(new URL('../../docs/examples/hybrid-astm.json', import.meta.url), 'utf8'))
const input = solverProject({
  ...base,
  mechanical: { ...base.mechanical, actions: { m_ed_fi_knm: 150, v_ed_fi_kn: 75 } },
})

it('normalizes default exposure and compares every face even when counts agree', () => {
  const defaults = initialState.exposure!
  expect(differences(initialState, { ...initialState, exposure: null }, defaults)).toEqual([])
  expect(
    differences(
      initialState,
      { ...initialState, exposure: ['ambient', 'fire', 'fire', 'fire'], duration: '90', fire: 'astm_e119' },
      defaults,
    ),
  ).toEqual(['exposure', 'fire', 'duration'])
  expect(differences(initialState, { ...initialState, dims: { ...initialState.dims, b: '301' } }, defaults)).toEqual([
    'section',
  ])
})

it('keeps the original project and row axis intact when promoting samples', () => {
  const original = solverProject(base)
  const row = { face: 'bottom', row: 0 } as const
  const variant = promote(base, { ...row, parameter: 'diameter_mm' }, 18)
  expect(variant.mechanical?.reinforcement?.bottom?.[0]).toMatchObject({ diameter_mm: 18, a_mm: 40 })
  expect(
    promote(base, { ...row, parameter: 'f_fu_mpa' }, 850).mechanical?.reinforcement?.bottom?.[0].material,
  ).toMatchObject({ f_fu_mpa: 850 })
  expect(promote(base, { parameter: 'f_ck_mpa' }, 35).mechanical?.materials?.f_ck_mpa).toBe(35)
  expect(solverProject(base)).toBe(original)
})

it('keeps signed WASM differences and suppresses incomparable times', () => {
  const sim = simulate(input)
  try {
    const b = JSON.parse(input)
    b.reinforcement.bottom[0].a_mm = 50
    const compare = (): Pair => JSON.parse(sim.compare(input, JSON.stringify({ kind: 'variants', project: b })))
    const pair = compare()
    expect(delta(pair, 'sagging', 30)).toBeCloseTo(48.99, 2)
    expect(delta(pair, 'hogging', 30)).toBeCloseTo(-0.48, 2)
    expect(delta(pair, 'shear', 30)).toBeCloseTo(0.0027, 4)
    expect(capacity(pair.b, 'hogging', 30)).toBeLessThan(0)
    expect(pair.failure_delta_min).toBeCloseTo(7.82, 2)
    b.actions.m_ed_fi_knm = -40
    const mixed = compare()
    expect(mixed.failure_delta_min).toBeNull()
    expect(demand(mixed.b, 'hogging')).toBe(-40)
    expect(demand(mixed.b, 'sagging')).toBeNull()
    delete b.reinforcement.stirrups.f_fb_mpa
    expect(delta(compare(), 'shear', 30)).toBeNull()
  } finally {
    sim.free()
  }
})

it('traces both models on one retained mesh without overwriting mixed choices', () => {
  const sim = simulate(input)
  try {
    for (const model of ['bisby', 'saafi'] as const) {
      const updated = modelInput(input, model)
      const r = JSON.parse(updated).reinforcement
      expect(r.bottom[0].material.model).toBe(model)
      expect(r.stirrups.material.model).toBe(model)
      expect(r.top[0].material).toEqual({ type: 'steel' })
      expect(JSON.parse(sim.trace(updated, 30)).aci[0].steps).toContainEqual(
        expect.objectContaining({ quantity: 'gfrp_strength_factor' }),
      )
    }
    expect(JSON.parse(input).reinforcement.stirrups.material.model).toBeUndefined()
  } finally {
    sim.free()
  }
})

it('preserves order, gaps and missing demand across sweep batches', () => {
  expect(sweepValues('0 0.3 0.1', true)).toEqual([0, 0.1, 0.2, 0.3])
  expect(sweepValues('5 1 -2', true)).toEqual([5, 3, 1])
  expect(sweepValues('1 3 0', true)).toEqual([])
  expect(sweepValues('10 1 1', true)).toEqual([])
  const values = sweepValues('3, 2.5; 4 3', false)
  const json = solverProject(base)
  const sim = simulate(json)
  try {
    const batch = (values: number[]): Sample[] =>
      JSON.parse(sim.compare(json, JSON.stringify({ kind: 'sweep', parameter: 'n', face: 'bottom', row: 0, values })))
    const points = [...batch(values.slice(0, 2)), ...batch(values.slice(2))]
    expect(points).toEqual(batch(values))
    expect(points[1].error).toMatch(/positive integer/)
    expect(points[2].times?.first).toBeNull()
    expect(points[3]).toEqual(points[0])
  } finally {
    sim.free()
  }
})

it('distinguishes survival, unknown time and no demand in exported data', () => {
  expect(timeLabel({ status: 'survived', through_min: 120 }, false)).toBe('> 120 min')
  expect(timeLabel({ status: 'indeterminate', first_unknown_min: 2 }, false)).toBe('Indeterminate')
  expect(timeLabel(null, true)).toBe('Sin demanda')
  expect(csv([[1, -0.23, null, 'a "quote"']])).toBe('"1","-0.23","","a ""quote"""')
})

it('neutralizes formula-like text in CSV cells but never touches numbers', () => {
  for (const prefix of ['=', '+', '-', '@', '\t', '\r']) expect(csv([[prefix + 'x']])).toBe(`"'${prefix}x"`)
  expect(csv([['a=b']])).toBe('"a=b"')
  expect(csv([[-0.23, '-0.23']])).toBe(`"-0.23","'-0.23"`)
})
