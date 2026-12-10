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
      [{ ...ok, version: 2 }, 'unsupported_version'],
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
