import { describe, expect, it } from 'vitest'
import {
  DEFAULT_DIMS, DIM_KEYS, TEMPLATES, buildProject, dimLines, drawOutline, initialState, isLocked, paint, paintAll,
  fmt, resetIfEdgeCountChanged, setDim, setDuration, switchTemplate, translateError, type Exposure, type Template,
} from './builder'
import { rawOutline } from './rawOutline'
import { en } from './i18n/en'
import { es } from './i18n/es'

const parse = (s: Parameters<typeof buildProject>[0]) => JSON.parse(buildProject(s))

const numeric = (t: Template) => Object.fromEntries(Object.entries(DEFAULT_DIMS[t]).map(([k, v]) => [k, Number(v)]))

describe('buildProject', () => {
  it('initial state is today\'s 3-face beam, 120 min', () => {
    expect(parse(initialState)).toEqual({
      version: 3,
      section: { rect: { b: 300, h: 500 } },
      exposure: ['fire', 'fire', 'ambient', 'fire'],
      fire: 'iso834',
      duration_min: 120,
    })
  })

  it('builds each template with its dimensions and omits a null exposure', () => {
    for (const t of TEMPLATES) {
      const p = parse(switchTemplate(initialState, t))
      expect(p.exposure).toBeUndefined()
      expect(Object.keys(p.section)).toEqual([t])
      expect(p.section[t]).toEqual(numeric(t))
    }
  })

  it('sends a non-number dimension or duration as 0, so inspect reports it', () => {
    let s = setDim(initialState, 'b', '')
    s = setDim(s, 'h', 'abc')
    expect(parse(s).section.rect).toEqual({ b: 0, h: 0 })
    expect(parse(setDuration(initialState, '7.5')).duration_min).toBe(0)
    expect(parse(setDuration(initialState, '90')).duration_min).toBe(90)
  })
})

describe('state changes', () => {
  it('switchTemplate loads that template\'s defaults and resets exposure, keeping the duration', () => {
    const s = switchTemplate(setDuration(initialState, '60'), 'tee')
    expect(s).toMatchObject({ template: 'tee', dims: DEFAULT_DIMS.tee, exposure: null, duration: '60', notice: false })
    expect(DIM_KEYS.tee.every((k) => k in s.dims)).toBe(true)
  })

  it('paint copies the defaults when exposure is null and does not mutate', () => {
    const s = switchTemplate(initialState, 'rect')
    const defaults: Exposure[] = ['fire', 'fire', 'ambient', 'fire']
    const p = paint(s, defaults, 2, 'adiabatic')
    expect(p.exposure).toEqual(['fire', 'fire', 'adiabatic', 'fire'])
    expect(s.exposure).toBeNull()
    expect(paint(initialState, defaults, 9, 'fire')).toBe(initialState)
  })

  it('paintAll paints everything except the slab\'s locked side edges', () => {
    expect(paintAll(initialState, [], 'ambient').exposure).toEqual(['ambient', 'ambient', 'ambient', 'ambient'])
    const slab = switchTemplate(initialState, 'slab')
    const defaults: Exposure[] = ['fire', 'adiabatic', 'ambient', 'adiabatic']
    expect(paintAll(slab, defaults, 'fire').exposure).toEqual(['fire', 'adiabatic', 'fire', 'adiabatic'])
    expect(paint(slab, defaults, 1, 'fire')).toBe(slab)
    expect(isLocked('slab', 3)).toBe(true)
    expect(isLocked('rect', 3)).toBe(false)
  })

  it('resets exposure with a notice when the edge count changes (I beam 12 -> 8)', () => {
    let s = switchTemplate(initialState, 'i_beam')
    s = paintAll(s, Array(12).fill('fire'), 'fire')
    expect(s.exposure).toHaveLength(12)
    s = setDim(s, 'h', '270') // web height 270 - 120 - 150 = 0
    const outline = rawOutline('i_beam', { bft: 400, hft: 120, bw: 160, bfb: 300, hfb: 150, h: 270 })
    expect(outline.length / 2).toBe(8)
    const r = resetIfEdgeCountChanged(s, outline.length / 2)
    expect(r).toMatchObject({ exposure: null, notice: true })
    expect(resetIfEdgeCountChanged(s, 12)).toBe(s) // same count: untouched
    expect(resetIfEdgeCountChanged(s, 0)).toBe(s) // invalid dimensions (no outline): untouched
    expect(resetIfEdgeCountChanged(switchTemplate(s, 'i_beam'), 8).notice).toBe(false) // null exposure: nothing to reset
  })
})

describe('translateError', () => {
  const cases: [string, Record<string, unknown>, Template, string[], string[]][] = [
    ['json', { message: 'boom' }, 'rect', [], ['boom']],
    ['unsupported_version', { version: 7 }, 'rect', [], ['7']],
    ['exposure_count', { expected: 4, got: 1 }, 'rect', [], ['4', '1']],
    ['invalid_duration', {}, 'rect', ['duration'], []],
    ['non_finite', {}, 'rect', [], []],
    ['too_few_edges', {}, 'rect', [], []],
    ['not_orthogonal', { edge: 2 }, 'rect', [], ['3']],
    ['self_intersecting', { a: 0, b: 4 }, 'rect', [], ['1', '5']],
    ['no_fire_edge', {}, 'rect', [], []],
    ['invalid_dimension', { name: 'bf' }, 'tee', ['bf'], ['b_f']],
    ['web_wider_than_flange', {}, 'tee', ['bw', 'bf'], []],
    ['web_wider_than_flange', {}, 'i_beam', ['bw', 'bft', 'bfb'], []],
    ['flanges_too_tall', {}, 'tee', ['hf', 'h'], []],
    ['flanges_too_tall', {}, 'i_beam', ['hft', 'hfb', 'h'], []],
    ['duration_range', { min: 15, max: 240, got: 300 }, 'rect', ['duration'], ['15', '240', '300']],
    ['too_many_nodes', { nodes: 90000, max: 40401 }, 'rect', [], ['90000', '40401']],
    ['mechanical_value', { path: 'actions.v_ed_fi_kn' }, 'rect', [], ['actions.v_ed_fi_kn']],
    ['concrete_strength', { path: 'materials.f_ck_mpa' }, 'rect', [], ['materials.f_ck_mpa']],
    ['reinforcement_outside', { path: 'reinforcement.top[0]' }, 'tee', [], ['reinforcement.top[0]']],
    ['reinforcement_spacing', { path: 'reinforcement.bottom[1]' }, 'rect', [], ['reinforcement.bottom[1]']],
  ]
  it.each(cases)('%s (%s)', (code, params, template, fields, shown) => {
    for (const dict of [es, en]) {
      const r = translateError(code, params, dict, template)
      expect(r.message.trim()).not.toBe('')
      expect(r.message).not.toMatch(/\{\w+\}/) // every placeholder interpolated
      expect(r.fields).toEqual(fields)
      for (const v of shown) expect(r.message).toContain(v)
    }
  })

  it('es and en have their own message for every Rust error code, never the fallback', () => {
    const codes = ['json', 'unsupported_version', 'unsupported_fire', 'exposure_count', 'invalid_duration', 'non_finite', 'too_few_edges', 'not_orthogonal',
      'self_intersecting', 'no_fire_edge', 'invalid_dimension', 'detail_too_small', 'web_wider_than_flange', 'flanges_too_tall', 'duration_range', 'too_many_nodes',
      'mechanical_value', 'concrete_strength', 'reinforcement_outside', 'reinforcement_spacing']
    for (const dict of [es, en]) {
      for (const code of codes) {
        expect(Object.hasOwn(dict.builder.errors, code), code).toBe(true)
        for (const template of TEMPLATES) {
          const msg = translateError(code, { name: 'h', message: 'x' }, dict, template).message
          expect(msg, `${code}/${template}`).not.toBe(fmt(dict.builder.errors.unknown, { code }))
        }
      }
    }
  })

  it('words the T (one flange) and I (two flanges) cases differently', () => {
    expect(translateError('web_wider_than_flange', {}, es, 'tee').message).toContain('el ala')
    expect(translateError('web_wider_than_flange', {}, es, 'i_beam').message).toContain('un ala')
  })

  it('has a message for an unknown code', () => {
    expect(translateError('whatever', {}, es, 'rect').message).toContain('whatever')
  })
})

describe('drawOutline and dimLines', () => {
  it('draws the slab as a 3·h wide segment', () => {
    expect(drawOutline('slab', rawOutline('slab', { h: 200 }))).toEqual([0, 0, 600, 0, 600, 200, 0, 200])
  })

  it('returns one finite line per template dimension, keyed by the dimension', () => {
    for (const t of TEMPLATES) {
      const lines = dimLines(t, drawOutline(t, rawOutline(t, numeric(t))))
      expect(lines.map((l) => l.key).sort()).toEqual([...DIM_KEYS[t]].sort())
      for (const l of lines) for (const v of [l.from, l.to, l.at, l.offset]) expect(Number.isFinite(v)).toBe(true)
    }
  })

  it('measures what it labels', () => {
    const len = (t: Template, d: Record<string, number>) =>
      Object.fromEntries(dimLines(t, drawOutline(t, rawOutline(t, d))).map((l) => [l.key, l.to - l.from]))
    expect(len('rect', { b: 300, h: 500 })).toEqual({ b: 300, h: 500 })
    expect(len('slab', { h: 200 })).toEqual({ h: 200 })
    expect(len('tee', numeric('tee'))).toEqual(numeric('tee'))
    expect(len('i_beam', numeric('i_beam'))).toEqual(numeric('i_beam'))
  })

  it('handles the I beam without web (8 vertices): bw sits on the flange junction', () => {
    const d = { bft: 400, hft: 120, bw: 160, bfb: 300, hfb: 150, h: 270 }
    const lines = dimLines('i_beam', drawOutline('i_beam', rawOutline('i_beam', d)))
    expect(lines).toHaveLength(6)
    expect(lines.find((l) => l.key === 'bw')).toMatchObject({ at: 150, from: 200, to: 200, noLine: true }) // input only, no zero-length line
    expect(lines.filter((l) => l.noLine)).toHaveLength(1)
    expect(lines.find((l) => l.key === 'hft')).toMatchObject({ from: 150, to: 270 })
  })
})
