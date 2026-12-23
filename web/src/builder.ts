import { projectV3, type FireCurve, type Layout } from './projectV3'
import { complete, identified, type MechanicalFields } from './reinforcement'
import { readReport, writeReport, type Report, type ReportFile } from './report'
import type { Lang } from './i18n'
import type { es } from './i18n/es'

/** Pure logic of the section builder (no React, no wasm). Lengths in mm unless noted. */

export type Template = 'rect' | 'slab' | 'tee' | 'i_beam'
export type Exposure = 'fire' | 'ambient' | 'adiabatic'
export type Dict = typeof es

export const TEMPLATES: Template[] = ['rect', 'slab', 'tee', 'i_beam']
/** Position = the wasm exposure code (0 fire, 1 ambient, 2 adiabatic). */
export const EXPOSURES: Exposure[] = ['fire', 'ambient', 'adiabatic']

/** Editable dimensions of each template, in display order. */
export const DIM_KEYS: Record<Template, string[]> = {
  rect: ['b', 'h'],
  slab: ['h'],
  tee: ['bf', 'hf', 'bw', 'h'],
  i_beam: ['bft', 'hft', 'bw', 'bfb', 'hfb', 'h'],
}

export const DEFAULT_DIMS: Record<Template, Record<string, string>> = {
  rect: { b: '300', h: '500' },
  slab: { h: '200' },
  tee: { bf: '600', hf: '150', bw: '250', h: '600' },
  i_beam: { bft: '400', hft: '120', bw: '160', bfb: '300', hfb: '150', h: '700' },
}

/** Plain-text symbol of a dimension, for messages. */
export const SYMBOL: Record<string, string> = {
  b: 'b', h: 'h', bf: 'b_f', hf: 'h_f', bw: 'b_w', bft: 'b_ft', hft: 'h_ft', bfb: 'b_fb', hfb: 'h_fb',
}

export interface BuilderState {
  fire: FireCurve
  template: Template
  /** Raw input text per dimension [mm]. */
  dims: Record<string, string>
  /** null = the template's default exposure. */
  exposure: Exposure[] | null
  /** Raw input text [min]. */
  duration: string
  /** True right after the exposure was reset because the edge count changed. */
  notice: boolean
  /** Mechanical inputs validated by Rust and carried through file and link saves. */
  mechanical?: MechanicalFields
  report?: Report
}

/** Only these inputs may enqueue a thermal calculation. */
export const thermalProject = (state: BuilderState) => solverProject({ ...state, mechanical: undefined })

/** Report edits cannot invalidate a mechanical check or reach the worker. */
export const solverProject = (state: BuilderState) => buildProject({ ...state, report: undefined })

const MECHANICAL_KEYS = ['reinforcement', 'materials', 'actions'] as const

/** Today's default: a beam exposed on 3 faces (bottom, right, left). */
export const initialState: BuilderState = {
  fire: 'iso834',
  template: 'rect',
  dims: { ...DEFAULT_DIMS.rect },
  exposure: ['fire', 'fire', 'ambient', 'fire'],
  duration: '120',
  notice: false,
}

/** A finite number from user text, else 0 (which the solver reports as an invalid dimension). */
const num = (s: string): number => {
  const n = s.trim() === '' ? NaN : Number(s)
  return Number.isFinite(n) ? n : 0
}

/** Project JSON (version 3) of the state. Non-numeric dimensions go out as 0, so `inspect` reports them. */
export function buildProject(s: BuilderState): string {
  const d = Object.fromEntries(DIM_KEYS[s.template].map((k) => [k, num(s.dims[k] ?? '')]))
  const section =
    s.template === 'rect' ? { rect: d } : s.template === 'slab' ? { slab: d } : s.template === 'tee' ? { tee: d } : { i_beam: d }
  const dur = num(s.duration)
  return JSON.stringify(projectV3({
    version: 3,
    section,
    ...(s.exposure ? { exposure: s.exposure } : {}),
    fire: s.fire,
    // Integer in u32 range; anything else goes out as 0 (invalid_duration).
    duration_min: Number.isInteger(dur) && dur > 0 ? Math.min(dur, 1e6) : 0,
    reinforcement: s.mechanical?.reinforcement,
    materials: s.mechanical?.materials,
    actions: s.mechanical?.actions,
    report: s.report && writeReport(s.report, s.mechanical?.reinforcement),
  }))
}

/** Pretty project JSON (2 spaces, trailing newline): what "Save" writes. Same key order as `buildProject`. */
export const prettyProject = (s: BuilderState): string => JSON.stringify(JSON.parse(buildProject(s)), null, 2) + '\n'

/** True when every dimension and the duration are numbers (so "Save" would not write placeholder zeros). */
export function isSavable(s: BuilderState): boolean {
  const n = (v: string) => v.trim() !== '' && Number.isFinite(Number(v))
  return complete(s.mechanical) && DIM_KEYS[s.template].every((k) => n(s.dims[k] ?? '')) && n(s.duration) && Number.isInteger(Number(s.duration))
}

/** Inverse of `buildProject` for a text the Rust reader already accepted. Only `JSON.parse`: nothing is evaluated. */
export function projectToState(json: string, language: Lang = 'es'): BuilderState {
  const p = JSON.parse(json) as MechanicalFields & {
    fire: FireCurve
    section: Record<string, Record<string, number>>
    exposure?: Exposure[]
    duration_min: number
    report?: ReportFile
  }
  const template = TEMPLATES.find((t) => t in p.section)
  if (!template) throw new Error('unknown section')
  if (p.reinforcement) p.reinforcement = identified(p.reinforcement)
  const mechanical = MECHANICAL_KEYS.filter((key) => p[key] != null).map((key) => [key, p[key]])
  return {
    fire: p.fire,
    template,
    dims: Object.fromEntries(DIM_KEYS[template].map((k) => [k, String(p.section[template][k])])),
    exposure: p.exposure ?? null,
    duration: String(p.duration_min),
    notice: false,
    ...(p.report ? { report: readReport(p.report, p.duration_min, language, p.reinforcement) } : {}),
    ...(mechanical.length ? { mechanical: Object.fromEntries(mechanical) } : {}),
  }
}

/** Failures of the file's schema: the builder is left untouched. Anything else (geometry, limits) is loaded and shown. */
const SCHEMA_CODES = ['json', 'unsupported_version', 'exposure_count', 'invalid_duration']

export type OpenResult = { ok: true; state: BuilderState } | { ok: false; code: string; params: Record<string, unknown> }

/** The Rust reader validates the schema. Keep GFRP files protected until the mechanical views support ACI. */
export function openProject(text: string, inspect: (json: string, withMesh: boolean) => RawInspection, language?: Lang): OpenResult {
  let i: Inspected
  try {
    i = readInspection(inspect(text, false))
  } catch {
    return { ok: false, code: 'internal', params: {} }
  }
  if (SCHEMA_CODES.includes(i.code)) return { ok: false, code: i.code, params: i.params }
  try {
    const { version, reinforcement: r } = JSON.parse(text) as { version: number; reinforcement?: Layout }
    const elements = [...(r?.bottom ?? []), ...(r?.top ?? []), r?.stirrups]
    if (elements.some(e => e?.material?.type === 'gfrp')) return { ok: false, code: 'unsupported_gfrp', params: {} }
    if (version > 3) return { ok: false, code: 'unsupported_version', params: { version } }
    return { ok: true, state: projectToState(text, language) }
  } catch {
    return { ok: false, code: 'internal', params: {} }
  }
}

/** Loads the template's defaults (dimensions and exposure); keeps the duration. */
export const switchTemplate = (s: BuilderState, template: Template): BuilderState => ({
  ...s,
  template,
  dims: { ...DEFAULT_DIMS[template] },
  exposure: null,
  notice: false,
})

export const setDim = (s: BuilderState, key: string, value: string): BuilderState => ({
  ...s,
  dims: { ...s.dims, [key]: value },
  notice: false,
})

export const setDuration = (s: BuilderState, duration: string): BuilderState => ({ ...s, duration, notice: false })

/** The slab's side edges (the strip's ends) are adiabatic symmetry planes: not paintable. */
export const isLocked = (template: Template, i: number): boolean => template === 'slab' && (i === 1 || i === 3)

/** Paints edge `i`; `defaults` are the template's exposures, used while `exposure` is null. */
export function paint(s: BuilderState, defaults: Exposure[], i: number, kind: Exposure): BuilderState {
  if (isLocked(s.template, i)) return s
  const base = s.exposure ?? defaults
  if (i < 0 || i >= base.length) return s
  const exposure = base.slice()
  exposure[i] = kind
  return { ...s, exposure, notice: false }
}

export function paintAll(s: BuilderState, defaults: Exposure[], kind: Exposure): BuilderState {
  const base = s.exposure ?? defaults
  const exposure = base.map((e, i) => (isLocked(s.template, i) ? e : kind))
  return { ...s, exposure, notice: false }
}

/** Back to the template default (with the notice) when the outline now has another number of edges. */
export function resetIfEdgeCountChanged(s: BuilderState, edgeCount: number): BuilderState {
  if (!s.exposure || edgeCount === 0 || s.exposure.length === edgeCount) return s
  return { ...s, exposure: null, notice: true }
}

/** Replaces `{name}` placeholders. */
export const fmt = (tpl: string, params: Record<string, unknown>): string =>
  tpl.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m))

/** Plain view of a wasm `Inspection` (so the logic here never touches wasm objects). */
export interface Inspected {
  barPositions?: Float64Array
  ok: boolean
  code: string
  params: Record<string, unknown>
  /** Raw template outline [m], flat x,y. Empty when the dimensions are invalid. */
  outline: Float64Array
  defaults: Exposure[]
  nodes: number
  meshNodes: Float64Array
  meshTriangles: Uint32Array
}

/** Structural type of the wasm `Inspection` getters (each call copies, so read once). */
export interface RawInspection {
  bar_positions?: Float64Array
  ok: boolean
  error_code: string
  error_params: string
  template_outline: Float64Array
  template_exposure: Uint8Array
  nodes_count: number
  mesh_nodes: Float64Array
  mesh_triangles: Uint32Array
  free(): void
}

export function readInspection(raw: RawInspection): Inspected {
  let params: Record<string, unknown> = {}
  try {
    params = JSON.parse(raw.error_params) as Record<string, unknown>
  } catch {
    // keep {}
  }
  const out: Inspected = {
    barPositions: raw.bar_positions,
    ok: raw.ok,
    code: raw.error_code,
    params,
    outline: raw.template_outline,
    defaults: Array.from(raw.template_exposure, (c) => EXPOSURES[c] ?? 'fire'),
    nodes: raw.nodes_count,
    meshNodes: raw.mesh_nodes,
    meshTriangles: raw.mesh_triangles,
  }
  raw.free()
  return out
}

/** Stand-in for an inspection that threw (the UI shows a generic message and blocks the calculation). */
export const failedInspection = (code = 'internal'): Inspected => ({
  ok: false, code, params: {}, outline: new Float64Array(0), defaults: [], nodes: 0, meshNodes: new Float64Array(0), meshTriangles: new Uint32Array(0),
})

export interface TranslatedError {
  message: string
  /** Dimension keys (or 'duration') the error belongs to. */
  fields: string[]
}

/** Localized message of a wasm failure code and the input fields it belongs to. */
export function translateError(code: string, params: Record<string, unknown>, t: Dict, template: Template): TranslatedError {
  const tee = template === 'tee'
  const p: Record<string, unknown> = { ...params }
  if (typeof p.name === 'string') p.name = SYMBOL[p.name] ?? p.name
  if (typeof p.edge === 'number') p.edge = p.edge + 1
  if (typeof p.a === 'number') p.a = p.a + 1
  if (typeof p.b === 'number') p.b = p.b + 1
  const errors = t.builder.errors as Record<string, string>
  // One flange in a T, two in an I: the wording differs.
  const key = tee && (code === 'web_wider_than_flange' || code === 'flanges_too_tall') ? `${code}_tee` : code
  const message = fmt(errors[key] ?? errors.unknown, { code, ...p })
  const fields =
    code === 'invalid_dimension' ? [String(params.name)]
    : code === 'web_wider_than_flange' ? (tee ? ['bw', 'bf'] : ['bw', 'bft', 'bfb'])
    : code === 'flanges_too_tall' ? (tee ? ['hf', 'h'] : ['hft', 'hfb', 'h'])
    : code === 'duration_range' || code === 'invalid_duration' ? ['duration']
    : []
  return { message, fields }
}

/** Drawing outline [mm], flat x,y. The slab is drawn as a wide segment (3·h), not as its 10 mm strip. */
export function drawOutline(template: Template, outlineM: ArrayLike<number>): number[] {
  const mm = Array.from(outlineM, (v) => Math.round(v * 1e6) / 1e3)
  if (template !== 'slab') return mm
  let h = 0
  for (let k = 1; k < mm.length; k += 2) h = Math.max(h, mm[k])
  return [0, 0, 3 * h, 0, 3 * h, h, 0, h]
}

/**
 * A dimension line. Model coordinates [mm], y up. `h` lines run along x from `from` to `to`
 * at height `at`; `v` lines run along y at abscissa `at`. `offset` [px] moves the line away from
 * the model (h: positive = down the screen; v: positive = right). The input sits at its middle.
 */
export interface DimLine {
  key: string
  orient: 'h' | 'v'
  from: number
  to: number
  at: number
  offset: number
  /** True when the line would have zero length (I beam without web): draw only the input. */
  noLine?: boolean
}

/** Dimension lines of a template, read off its drawing outline [mm] (raw vertex order). */
export function dimLines(template: Template, o: number[]): DimLine[] {
  const x = (i: number) => o[2 * i]
  const y = (i: number) => o[2 * i + 1]
  let W = 0, H = 0
  for (let i = 0; i < o.length / 2; i++) {
    W = Math.max(W, x(i))
    H = Math.max(H, y(i))
  }
  const hl = (key: string, from: number, to: number, at: number, offset: number): DimLine => ({ key, orient: 'h', from, to, at, offset })
  const vl = (key: string, from: number, to: number, at: number, offset: number): DimLine => ({ key, orient: 'v', from, to, at, offset })
  switch (template) {
    case 'rect':
      return [hl('b', 0, W, 0, 26), vl('h', 0, H, 0, -26)]
    case 'slab':
      return [vl('h', 0, H, 0, -30)]
    case 'tee':
      // vertices: 0 (xl,0) 1 (xr,0) 2 (xr,yu) 3 (bf,yu) 4 (bf,h) 5 (0,h) 6 (0,yu) 7 (xl,yu)
      return [hl('bf', 0, W, H, -24), hl('bw', x(0), x(1), 0, 26), vl('h', 0, H, 0, -26), vl('hf', y(2), H, W, 26)]
    case 'i_beam': {
      // 12 vertices: 0 (xlb,0) 1 (xrb,0) 2 (xrb,y1) 3 (xrw,y1) 4 (xrw,y2) 5 (xrt,y2) 6 (xrt,h) 7 (xlt,h)
      //              8 (xlt,y2) 9 (xlw,y2) 10 (xlw,y1) 11 (xlb,y1)
      // 8 vertices (no web): 0 (xlb,0) 1 (xrb,0) 2 (xrb,y1) 3 (xrt,y1) 4 (xrt,h) 5 (xlt,h) 6 (xlt,y1) 7 (xlb,y1)
      const web = o.length / 2 === 12
      const [r, l, y1, y2] = web ? [x(6), x(7), y(2), y(4)] : [x(4), x(5), y(2), y(2)]
      const bw = web ? hl('bw', x(10), x(3), (y1 + y2) / 2, 0) : { ...hl('bw', W / 2, W / 2, y1, 0), noLine: true }
      return [hl('bft', l, r, H, -24), hl('bfb', x(0), x(1), 0, 26), vl('h', 0, H, 0, -26), vl('hft', y2, H, r, 26), vl('hfb', 0, y1, x(1), 26), bw]
    }
  }
}
