import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it, vi } from 'vitest'
import {
  TEMPLATES, buildProject, initialState, isSavable, openProject, prettyProject, projectToState, setDim, setDuration, switchTemplate, translateError,
  type BuilderState, type Exposure,
} from './builder'
import { initSync, inspect, simulate } from './wasm/calcina_wasm.js'
import { en } from './i18n/en'
import { es } from './i18n/es'
import { thermalCache } from './thermalCache'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

const painted = (s: BuilderState): BuilderState => ({ ...s, exposure: Array.from({ length: s.template === 'tee' ? 8 : 4 }, (_, i) => (['fire', 'ambient', 'adiabatic'] as Exposure[])[i % 3]) })
const cases: [string, BuilderState][] = [
  ...TEMPLATES.map((t): [string, BuilderState] => [`${t} default`, switchTemplate(initialState, t)]),
  ['rect painted', painted(switchTemplate(initialState, 'rect'))],
  ['tee painted', painted(switchTemplate(initialState, 'tee'))],
  ['rect decimals', setDim(setDim(switchTemplate(initialState, 'rect'), 'b', '480.5'), 'h', '0.1')],
  ['i without web', setDim(switchTemplate(initialState, 'i_beam'), 'h', '270')],
]

describe('project <-> state', () => {
  it.each(cases)('%s round-trips', (_n, s) => {
    expect(projectToState(buildProject(s))).toEqual(s)
    expect(projectToState(prettyProject(s))).toEqual(s)
  })
})

it('reuses one thermal solve across mechanical edits and invalidates thermal changes', () => {
  const run = vi.fn(simulate)
  const get = thermalCache(run)
  const base = { ...JSON.parse(buildProject(initialState)), duration_min: 15, version: 2 }
  const bars = (n: number) => ({
    bottom: [{ n, diameter_mm: 16, a_mm: 40 }],
    stirrups: { diameter_mm: 8, spacing_mm: 150, legs: 2, cover_mm: 20 },
  })
  const original = JSON.stringify({ ...base, reinforcement: bars(3) })
  const first = get(original)
  const before = JSON.parse(first.check(original))
  const display = first.frames
  expect(display).toBeInstanceOf(Float32Array)
  structuredClone(display, { transfer: [display.buffer] })
  const edited = { ...base, reinforcement: bars(4) }
  expect(get(JSON.stringify(edited))).toBe(first)
  const input = JSON.stringify({ ...edited, actions: { m_ed_fi_knm: 50, v_ed_fi_kn: 20 } })
  const after = JSON.parse(get(input).check(input))
  expect(after.isotherm500.points).toHaveLength(16)
  expect(after.zones.points).toHaveLength(16)
  expect(after.bar_temperatures_c[15]).toHaveLength(4)
  expect(after.shear.points[15].leg_temperatures.sagging).toHaveLength(2)
  expect(after.isotherm500.points[15].sagging.moment).toBeGreaterThan(before.isotherm500.points[15].sagging.moment)
  expect(JSON.stringify(after)).not.toContain('"steps"')
  const trace = JSON.parse(get(input).trace(input, 15))
  expect(trace.isotherm500[0].resistance).toEqual(after.isotherm500.points[15].sagging)
  expect(trace.zones[1].resistance).toEqual(after.zones.points[15].hogging)
  expect(trace.shear.point).toEqual(after.shear.points[15])
  expect(trace.shear.directions[0].steps.length).toBeGreaterThan(0)
  for (const minute of [-1, 0.5, 16, NaN]) expect(() => first.trace(input, minute)).toThrow(/minute/)
  expect(get(JSON.stringify({ ...edited, materials: { f_ck_mpa: 35 } }))).toBe(first)
  expect(get(JSON.stringify({ ...edited, actions: { m_ed_fi_knm: 50 } }))).toBe(first)
  expect(first.frames[0]).toBe(20)
  expect(run).toHaveBeenCalledTimes(1)
  const longer = { ...edited, duration_min: 16 }
  expect(() => first.check(JSON.stringify(longer))).toThrow(/thermal inputs/)
  expect(() => first.trace(JSON.stringify(longer), 1)).toThrow(/thermal inputs/)
  const wider = { ...longer, section: { rect: { b: 350, h: 500 } } }
  get(JSON.stringify(longer))
  get(JSON.stringify(wider))
  const last = get(JSON.stringify({ ...wider, exposure: ['fire', 'ambient', 'ambient', 'ambient'] }))
  expect(run).toHaveBeenCalledTimes(4)
  last.free()
})

it('checks v3 on the retained WASM mesh and preserves hybrid inputs in the editor', () => {
  const project = JSON.parse(readFileSync(new URL('../../docs/examples/hybrid-astm.json', import.meta.url), 'utf8'))
  project.actions = { m_ed_fi_knm: 150, v_ed_fi_kn: 75 }
  const input = JSON.stringify(project)
  const opened = openProject(input, inspect)
  expect(opened.ok && isSavable(opened.state)).toBe(true)
  expect(opened.ok && JSON.parse(prettyProject(opened.state))).toEqual(project)
  const mesh = inspect(input, true)
  const sim = simulate(input)
  try {
    expect(mesh.ok).toBe(true)
    expect(JSON.parse(sim.thermal_metadata()).fire).toBe('astm_e119')
    const cold = JSON.parse(sim.check(input))
    expect(cold.anchorage.bottom[0].status).toBe('unevaluated')
    const start = Array(project.duration_min + 1).fill(null)
    start[43] = Array(mesh.nodes_count).fill(125)
    const checked = JSON.parse(sim.check(input, JSON.stringify({ start })))
    expect(checked.anchorage.bottom[0]).toMatchObject({ status: 'reached', first_minute: 43 })
    expect(checked.times).toEqual(cold.times)
    // Native CLI on the same 10 mm mesh, default time step and actions above.
    expect(checked.times.first.minute).toBeCloseTo(23.8609347186, 7)
    expect(checked.times.shear.minute).toBeCloseTo(32.7609737873, 7)
    expect(checked.flexure.points[60].sagging.moment).toBeCloseTo(22896.069839, 4)
    expect(checked.shear.points[60].resistance_n).toBeCloseTo(27657.308335, 4)
    expect(JSON.parse(sim.trace(input, 43)).aci).toHaveLength(2)
    const compare = (request: unknown) => JSON.parse(sim.compare(input, JSON.stringify(request)))
    const models = compare({ kind: 'models' })
    expect(models.differences).toHaveLength(61)
    expect(models.b.flexure).toEqual(checked.flexure)
    const iso = { ...project, fire: 'iso834' }
    expect(sim.matchesThermalInputs(JSON.stringify(iso))).toBe(false)
    expect(() => compare({ kind: 'variants', project: iso })).toThrow(/thermal inputs/)
    expect(() => sim.check(input, '{"start":[null]}')).toThrow(/including zero/)
    const sweep = compare({ kind: 'sweep', parameter: 'n', face: 'bottom', row: 0, values: [3, 2.5, 3] })
    expect(sweep[0].times).toEqual(checked.times)
    expect(sweep[1].error).toMatch(/positive integer/)
    expect(sweep[2]).toEqual(sweep[0])

    delete project.reinforcement.stirrups.f_fb_mpa
    const partial = JSON.stringify(project)
    const result = JSON.parse(sim.check(partial))
    expect(result.flexure).toEqual(checked.flexure)
    expect(result.shear).toBeNull()
    expect(result.shear_error).toBe('missing_bend_strength')
    expect(result.times.first).toEqual({ status: 'indeterminate', first_unknown_min: 0 })
    expect(JSON.parse(sim.trace(partial, 43)).shear_error).toBe(result.shear_error)
  } finally {
    mesh.free()
    sim.free()
  }
})

describe('open filter', () => {
  const ok = JSON.parse(buildProject(initialState))
  const open = (o: unknown) => openProject(typeof o === 'string' ? o : JSON.stringify(o), inspect)
  it.each([['iso834', 945.3], ['astm_e119', 927]] as const)('round-trips %s with its gas history', (fire, expected) => {
    const input = prettyProject({ ...initialState, fire, duration: '60' })
    const result = open(input)
    expect(result.ok && prettyProject(result.state)).toBe(input)
    const sim = simulate(input)
    try {
      const metadata = JSON.parse(sim.thermal_metadata())
      expect(metadata.fire).toBe(fire)
      expect(metadata.gas_c).toHaveLength(61)
      expect(metadata.gas_c[60]).toBeCloseTo(expected, 1)
    } finally {
      sim.free()
    }
  })
  it('reports an unsupported fire in both languages without returning a replacement builder state', () => {
    const input = readFileSync(new URL('../../docs/examples/parametric-sx042a.json', import.meta.url), 'utf8')
    const result = open(input)
    expect(result).toEqual({ ok: false, code: 'unsupported_fire', params: {} })
    if (result.ok) throw new Error('Expected the editor to keep the current project')
    for (const [dict, phrase] of [[es, 'fuego paramétrico'], [en, 'parametric fires']] as const) {
      const { message } = translateError(result.code, result.params, dict, initialState.template)
      expect(message).toContain(phrase)
      expect(message).not.toContain('JSON')
    }
  })
  it('rejects schema errors', () => {
    const codes = [
      ['{', 'json'],
      [{ ...ok, version: 5 }, 'unsupported_version'],
      [{ ...ok, exposure: ['fire'] }, 'exposure_count'],
      [{ ...ok, duration_min: 0 }, 'invalid_duration'],
      [{ ...ok, extra: 1 }, 'json'],
    ] as const
    for (const [input, code] of codes) {
      const r = open(input)
      expect(r.ok).toBe(false)
      if (!r.ok) expect(r.code).toBe(code)
    }
  })
  it('handles __proto__ input safely', () => {
    const r = open('{"__proto__":{"polluted":1}}')
    expect(r.ok).toBe(false)
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
  })
  it('reports an inspect that throws as internal', () => {
    const r = openProject('{}', () => { throw new Error('boom') })
    expect(r).toEqual({ ok: false, code: 'internal', params: {} })
  })
  it('loads geometry errors and valid files', () => {
    const wide = open({ ...ok, section: { tee: { bf: 100, hf: 50, bw: 200, h: 300 } } })
    expect(wide.ok && wide.state.template).toBe('tee')
    expect(wide.ok && wide.state.dims).toEqual({ bf: '100', hf: '50', bw: '200', h: '300' })
    const good = open(prettyProject(painted(switchTemplate(initialState, 'tee'))))
    expect(good.ok && good.state.exposure).toHaveLength(8)
  })
  it('upgrades v1 and preserves v2 mechanical inputs through edits', () => {
    const legacy = open({ ...ok, version: 1 })
    expect(legacy.ok && JSON.parse(buildProject(legacy.state))).toEqual(ok)
    const mechanical = {
      reinforcement: {
        bottom: [{ n: 3, diameter_mm: 16, a_mm: 35 }],
        stirrups: { diameter_mm: 8, spacing_mm: 150, legs: 2, cover_mm: 18, theta_deg: 30 },
      },
      materials: { steel: 'cold_worked', f_yk_mpa: 500 },
      actions: { m_ed_fi_knm: -40 },
    }
    const current = open({ ...ok, ...mechanical, version: 2 })
    expect(current.ok && JSON.parse(prettyProject(setDuration(current.state, '90'))))
      .toEqual({ ...ok, ...mechanical, duration_min: 90, reinforcement: {
        bottom: [{ ...mechanical.reinforcement.bottom[0], material: { type: 'steel' } }],
        stirrups: { ...mechanical.reinforcement.stirrups, material: { type: 'steel' } },
      } })

    const narrow = { ...ok, ...mechanical, version: 2, section: { rect: { b: 140, h: 500 } } }
    const result = inspect(JSON.stringify(narrow), false)
    expect(result.error_code).toBe('reinforcement_spacing')
    expect(JSON.parse(result.error_params)).toEqual({ path: 'reinforcement.bottom[0]' })
    result.free()
  })
})

describe('isSavable', () => {
  it('blocks non-numeric dims and duration', () => {
    const s = switchTemplate(initialState, 'rect')
    expect(isSavable(s)).toBe(true)
    expect(isSavable(setDim(s, 'b', ''))).toBe(false)
    expect(isSavable(setDuration(s, 'abc'))).toBe(false)
    expect(isSavable(setDim(s, 'b', '-5'))).toBe(true)
  })
})

describe('web <-> CLI fixture', () => {
  it('saves exactly docs/examples/tee-web.json', () => {
    let s = switchTemplate(initialState, 'tee')
    for (const [k, v] of Object.entries({ bf: '480', hf: '160', bw: '160', h: '480' })) s = setDim(s, k, v)
    s = setDuration(s, '60')
    const exposure: Exposure[] = ['fire', 'ambient', 'fire', 'adiabatic', 'ambient', 'adiabatic', 'fire', 'fire']
    s = { ...s, exposure }
    expect(prettyProject(s)).toBe(readFileSync(new URL('../../docs/examples/tee-web.json', import.meta.url), 'utf8'))
  })
})
