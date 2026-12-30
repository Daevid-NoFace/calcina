import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { projectToState, solverProject } from './builder'
import { differences } from './comparison'
import { damageAt } from './damage'
import { governingSeries, histories, milestones } from './fireHistory'
import { isotherm } from './isotherms'
import type { SolverResult } from './types'
import type { Check } from './resistance'
import type { AciCheck } from './AciPanel'

beforeAll(() => initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) }))
const example = (name: string) =>
  JSON.parse(readFileSync(new URL('../../docs/examples/' + name + '.json', import.meta.url), 'utf8'))
const beam = example('parametric-beam')
const state = projectToState(JSON.stringify(beam))

it('compares fire inputs by value across independent files and key orders', () => {
  const other = projectToState(JSON.stringify(beam))
  other.fire = { parametric: { growth: 'medium', q_td: 100, b: 1500, o: 0.15 } }
  expect(differences(state, other, [])).toEqual([])
  for (const patch of [{ o: 0.16 }, { growth: 'slow' as const }, { b: 1499 }, { q_td: 101 }]) {
    expect(differences(state, { ...other, fire: { parametric: { ...other.fire.parametric, ...patch } } }, [])).toEqual([
      'fire',
    ])
  }
})

it('keeps the first cooling failure after recovery and derives the seven beam events', () => {
  const input = solverProject(state)
  const sim = simulate(input)
  try {
    const metadata = JSON.parse(sim.thermal_metadata())
    const check: Check = JSON.parse(sim.check(input))
    const row = governingSeries(histories(check))!
    expect(check.zones).toBeNull()
    expect(row.failure?.status).toBe('failed_cooling')
    expect(metadata.annex_a.peak_c).toBeCloseTo(627.552374, 5)
    expect(metadata.exposed_h_w_m2_k).toBe(35)
    const events = milestones(metadata, row)
    expect(events.map((e) => Math.ceil(e.time))).toEqual([20, 22, 23, 27, 30, 32, 240])
    expect(events[2].time).toBeCloseTo(22.654646, 5)
    expect(events[4].time).toBeCloseTo(29.228885, 5)
    expect(row.values[32]).toBeGreaterThan(7.6)
    const r: SolverResult = {
      metadata,
      input,
      minutes: sim.minutes,
      frames: sim.frames,
      nodes: sim.nodes,
      triangles: sim.triangles,
      exposure: sim.exposure,
      outline: sim.outline,
      d500: sim.d500,
    }
    const n = r.nodes.length / 2
    const contour = (m: number) => isotherm(r.frames.subarray(m * n, (m + 1) * n), r, 500)
    expect(contour(22).length).toBeGreaterThan(0)
    expect(damageAt(r, 22).outline).not.toBe('')
    expect(contour(32)).toHaveLength(0)
    expect(damageAt(r, 32).area).not.toBe('')
    expect(damageAt(r, 32).outline).not.toBe('')
    expect(damageAt(r, 0)).toEqual({ outline: '', area: '' })
  } finally {
    sim.free()
  }
})

it.each([
  [15, 1, 'fire_not_completed'],
  [240, 1, 'survived'],
  [240, 8.5, 'failed_heating'],
  [240, -0.75, 'failed_heating'],
] as const)('preserves Rust outcome at %i min under %f kN·m', (duration_min, m_ed_fi_knm, status) => {
  const input = JSON.stringify({ ...beam, duration_min, actions: { m_ed_fi_knm } })
  const sim = simulate(input)
  try {
    const row = governingSeries(histories(JSON.parse(sim.check(input))))
    expect(row?.failure?.status).toBe(status)
    expect(row?.id).toBe(m_ed_fi_knm < 0 ? 'hogging' : 'sagging')
    if (duration_min === 15)
      expect(milestones(JSON.parse(sim.thermal_metadata()), row).map((e) => e.kind)).toEqual(['end'])
  } finally {
    sim.free()
  }
})

it('keeps the unknown shear outcome of a hybrid without bend strength', () => {
  const hybrid = example('hybrid-astm')
  delete hybrid.reinforcement.stirrups.f_fb_mpa
  const input = JSON.stringify({ ...hybrid, version: 4, fire: beam.fire, actions: beam.actions })
  const sim = simulate(input)
  try {
    const result: AciCheck = JSON.parse(sim.check(input))
    expect(result.times.first?.status).toBe('indeterminate')
    expect(governingSeries(histories(result))?.failure).toEqual(result.times.first)
  } finally {
    sim.free()
  }
})

it('uses the WASM limits for a long fire and retains a numerical-only result', () => {
  const input = JSON.stringify({
    ...beam,
    duration_min: 480,
    fire: { parametric: { ...beam.fire.parametric, o: 0.1, q_td: 900 } },
  })
  const sim = simulate(input)
  try {
    expect(sim.minutes).toBe(480)
    const result: Check = JSON.parse(sim.check(input))
    expect(result.isotherm500.parametric_limits).toMatchObject({
      opening_ok: false,
      minimum_width_m: null,
      numerical_only: true,
    })
    expect(histories(result)[0].values).toHaveLength(481)
  } finally {
    sim.free()
  }
})

it('keeps GFRP capacity histories available without a demand', () => {
  const reinforcement = example('hybrid-astm').reinforcement
  delete reinforcement.top
  delete reinforcement.stirrups
  const input = JSON.stringify({ ...example('hybrid-astm'), version: 4, reinforcement, fire: beam.fire })
  const sim = simulate(input)
  try {
    const result: AciCheck = JSON.parse(sim.check(input))
    const rows = histories(result)
    expect(governingSeries(rows)).toBeUndefined()
    expect(rows[0].values[0]).toBeGreaterThan(0)
    const hogging = result.flexure.points[0].hogging
    if (hogging.status !== 'calculated') throw new Error(hogging.status)
    expect(rows[1].values[0]).toBeCloseTo(hogging.moment / 1000, 10)
    expect(rows[1].values[0]).toBeLessThan(0)
  } finally {
    sim.free()
  }
})
