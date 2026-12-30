import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { comparisons, directions, governing, moment, utilization, type Check, type Comparison } from './resistance'
import { zoneOutline } from './zoneOutline'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

const beam = JSON.parse(readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8'))

it.each([60, -60])('matches real WASM checks at every minute for M = %i kN·m', action => {
  const input = JSON.stringify({ ...beam, actions: { m_ed_fi_knm: action, v_ed_fi_kn: 35 } })
  const sim = simulate(input)
  try {
    const raw = JSON.parse(sim.check(input))
    const check: Check = raw
    const direction = action > 0 ? 'sagging' : 'hogging'
    expect(directions('auto', check)).toEqual([direction])
    expect(directions('both', check)).toEqual(['sagging', 'hogging'])
    for (let minute = 0; minute <= sim.minutes; minute++) {
      const [iso, zone, shear] = comparisons(check, minute)
      for (const row of [iso, zone]) {
        const method = raw[row.method]
        const expected = method.points[minute][direction].moment / 1000
        expect(row.capacity).toBeCloseTo(expected, 10)
        expect(row.ratio).toBeCloseTo(Math.abs(action / expected), 10)
        expect(row.failure).toEqual(method.demand.failure)
      }
      expect(iso.rating).toBe(raw.isotherm500.demand.class_r_min)
      expect(zone.rating).toBeNull()
      expect(zone.threshold).toBe(raw.zones.demand.numerical_threshold_min)
      expect(shear.capacity).toBeCloseTo(raw.shear.points[minute].resistance_n / 1000, 10)
      expect(shear.ratio).toBeCloseTo(35000 / raw.shear.points[minute].resistance_n, 10)
      expect(shear.failure).toEqual(raw.shear.failure)
    }
    const steps = JSON.parse(sim.trace(input, 60)).zones[0].steps
    const offsets = steps.filter((s: { quantity: string }) => s.quantity === 'zone_applied_setback')
    expect(check.zones!.setbacks_m[0]).toEqual([0, 0, 0, 0])
    expect(check.zones!.setbacks_m[60]).toEqual([offsets[0].value, offsets[1].value, 0, offsets[2].value])
  } finally {
    sim.free()
  }
})

it('has curves but no demand summary for absent and zero actions', () => {
  const sim = simulate(JSON.stringify(beam))
  try {
    for (const actions of [undefined, { m_ed_fi_knm: 0, v_ed_fi_kn: 0 }]) {
      const check: Check = JSON.parse(sim.check(JSON.stringify({ ...beam, actions })))
      expect(directions('auto', check)).toEqual(['sagging', 'hogging'])
      expect(comparisons(check, 0)).toEqual([])
      expect(check.isotherm500.points.length).toBe(61)
    }
  } finally {
    sim.free()
  }
})

const sample = (method: Comparison['method'], time: number, ratio: number): Comparison => ({
  method, failure: { status: 'failed', minute: time }, action: 1, capacity: 1 / ratio, ratio,
})

it('distinguishes peak utilization from first failure and excludes zones', () => {
  const rows = [sample('isotherm500', 20.25, 0.6), sample('zones', 12, 2), sample('shear', 30, 0.8)]
  expect(governing(rows)).toMatchObject({ global: 'isotherm500', first: 20.25, instant: 'shear', peak: 0.8, partial: false })
  expect(governing(rows.slice(0, 2)).partial).toBe(true)
  expect(governing([rows[0], sample('shear', 20.25, 0.6)])).toMatchObject({ global: 'both', instant: 'both' })
})

it('only reports an earlier failure if proven before the gap', () => {
  const gap: Comparison = { ...sample('shear', 12, 0.6), failure: { status: 'indeterminate', first_unknown_min: 12 }, ratio: null }
  expect(governing([sample('isotherm500', 11.5, 0.7), gap])).toMatchObject({ global: 'unknown', instant: 'unknown' })
  expect(governing([sample('isotherm500', 10.5, 0.7), gap]).global).toBe('isotherm500')
  expect(moment({ status: 'indeterminate' })).toBeNull()
  expect(moment({ status: 'no_effective_concrete' })).toBe(0)
  expect(utilization(1, 0)).toBe(Infinity)
  expect(utilization(1, null)).toBeNull()
})

it('clips overlapping bands and handles a re-entrant corner without internal seams', () => {
  const rect = new Float64Array([0, 0, 4, 0, 4, 5, 0, 5])
  expect(zoneOutline(rect, [1, 1, 0, 1])).toBe('M1 1V5M3 1V5M1 1H3M1 5H3')
  expect(zoneOutline(rect, [0, 3, 0, 2])).toBe('')
  const tee = new Float64Array([1, 0, 3, 0, 3, 4, 4, 4, 4, 5, 0, 5, 0, 4, 1, 4])
  const path = zoneOutline(tee, [0, 0, 0, 0, 0, 0, 0, 0])
  expect(path).toContain('M0 4H1')
  expect(path).not.toContain('M1 4H3')
})
