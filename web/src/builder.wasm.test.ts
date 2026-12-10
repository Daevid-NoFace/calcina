import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import { DEFAULT_DIMS, TEMPLATES, buildProject, dimLines, drawOutline, initialState, readInspection, setDim, switchTemplate, type BuilderState, type Template } from './builder'
import { en } from './i18n/en'
import { es } from './i18n/es'
import { rawOutline } from './rawOutline'
import { initSync, inspect } from './wasm/calcina_wasm.js'

// Pins the vertex-order contract between the solver's templates and the TS builder (needs `pnpm build:wasm`;
// CI runs `pnpm build` before `pnpm test`).
beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

const numeric = (d: Record<string, string>) => Object.fromEntries(Object.entries(d).map(([k, v]) => [k, Number(v)]))
const cases: [string, BuilderState][] = [
  ...TEMPLATES.map((t): [string, BuilderState] => [t, switchTemplate(initialState, t)]),
  ['i_beam without web', setDim(switchTemplate(initialState, 'i_beam'), 'h', '270')],
]

describe('wasm template contract', () => {
  it.each(cases)('%s: outline, edge names and dimension lines match the solver', (_name, s) => {
    const t: Template = s.template
    const i = readInspection(inspect(buildProject(s), false))
    expect(i.ok).toBe(true)
    const mine = rawOutline(t, numeric(s.dims))
    expect(i.outline).toHaveLength(mine.length)
    mine.forEach((v, k) => expect(i.outline[k]).toBeCloseTo(v, 9))
    expect(i.defaults).toHaveLength(mine.length / 2)
    // Edge names: one per edge in both languages.
    const n = mine.length / 2
    for (const d of [es, en]) {
      const names = t === 'i_beam' ? (n === 12 ? d.builder.edgeNames.i12 : d.builder.edgeNames.i8) : d.builder.edgeNames[t]
      expect(names.split('|')).toHaveLength(n)
    }
    // Dimension lines read off the solver's outline measure the typed dimensions.
    const dims = numeric(s.dims)
    for (const l of dimLines(t, drawOutline(t, i.outline))) {
      if (!l.noLine) expect(l.to - l.from).toBeCloseTo(dims[l.key], 6)
    }
  })

  it('defaults of the templates', () => {
    expect(Object.keys(DEFAULT_DIMS)).toEqual(['rect', 'slab', 'tee', 'i_beam'])
    expect(readInspection(inspect(buildProject(switchTemplate(initialState, 'slab')), false)).defaults).toEqual(['fire', 'adiabatic', 'ambient', 'adiabatic'])
  })
})
