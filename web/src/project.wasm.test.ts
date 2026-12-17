import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import {
  TEMPLATES, buildProject, initialState, isSavable, openProject, prettyProject, projectToState, setDim, setDuration, switchTemplate,
  type BuilderState, type Exposure,
} from './builder'
import { initSync, inspect } from './wasm/calcina_wasm.js'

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

describe('open filter', () => {
  const ok = JSON.parse(buildProject(initialState))
  const open = (o: unknown) => openProject(typeof o === 'string' ? o : JSON.stringify(o), inspect)
  it('rejects schema errors', () => {
    const codes = [
      ['{', 'json'],
      [{ ...ok, version: 3 }, 'unsupported_version'],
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
    const current = open({ ...ok, ...mechanical })
    expect(current.ok && JSON.parse(prettyProject(setDuration(current.state, '90'))))
      .toEqual({ ...ok, ...mechanical, duration_min: 90 })

    const narrow = { ...ok, ...mechanical, section: { rect: { b: 140, h: 500 } } }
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
