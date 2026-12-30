import { solverProject, type BuilderState, type Exposure } from './builder'
import type { Face } from './reinforcement'
import type { AciCheck } from './AciPanel'
import { moment, type Failure } from './resistance'

export type Compare = (input: string, request: string | number) => Promise<string>
export type Times = { first: Failure | null; flexure: Failure | null; shear: Failure | null; governing: string | null }
export type Variant = Pick<AciCheck, 'actions' | 'flexure' | 'shear' | 'shear_error'> & { method: string; times: Times }
export type Pair = {
  a: Variant
  b: Variant
  differences: { minute: number; sagging_nm: number | null; hogging_nm: number | null; shear_n: number | null }[]
  failure_delta_min: number | null
}
export type Sample = { value: number; times: Times | null; error: string | null }
export type Parameter = 'a_mm' | 'diameter_mm' | 'n' | 'f_fu_mpa' | 'f_ck_mpa'
export type Target = { parameter: Parameter; face?: Face; row?: number }
export const series = ['sagging', 'hogging', 'shear'] as const
export type Metric = (typeof series)[number]

export function differences(a: BuilderState, b: BuilderState, defaults: Exposure[]) {
  const section = (state: BuilderState) => JSON.stringify(JSON.parse(solverProject(state)).section)
  const exposure = (state: BuilderState) => (state.exposure ?? defaults).join(',')
  return (['section', 'exposure', 'fire', 'duration'] as const).filter((key) => {
    if (key === 'section') return section(a) !== section(b)
    if (key === 'exposure') return exposure(a) !== exposure(b)
    if (key === 'duration') return Number(a.duration) !== Number(b.duration)
    if (typeof a.fire === 'string' || typeof b.fire === 'string') return a.fire !== b.fire
    const x = a.fire.parametric, y = b.fire.parametric
    return x.o !== y.o || x.b !== y.b || x.q_td !== y.q_td || x.growth !== y.growth
  })
}

export function capacity(v: Variant, key: Metric, minute: number) {
  if (key !== 'shear') return moment(v.flexure.points[minute][key])
  const force = v.shear?.points[minute].resistance_n
  return force == null ? null : force / 1000
}

export function delta(pair: Pair, key: Metric, minute: number) {
  const d = pair.differences[minute]
  const value = key === 'shear' ? d.shear_n : key === 'sagging' ? d.sagging_nm : d.hogging_nm
  return value == null ? null : value / 1000
}

export function demand(v: Variant, key: Metric) {
  if (key === 'shear') return v.actions.v_ed_fi_kn ?? null
  const m = v.actions.m_ed_fi_knm
  return m == null || (key === 'sagging' ? m < 0 : m > 0) ? null : m
}

export function sweepValues(input: string, interval: boolean): number[] {
  if (/^[,;]|[,;]$|[,;]\s*[,;]/.test(input.trim())) return []
  const values = input
    .trim()
    .split(/[\s,;]+/)
    .map(Number)
  if (!input.trim() || values.some((x) => !Number.isFinite(x))) return []
  if (!interval) return values.length <= 10000 ? values : []
  const [start, end, step] = values
  const count = Math.floor((end - start) / step + 1e-10) + 1
  if (values.length !== 3 || !(count > 0 && count <= 10000)) return []
  return Array.from({ length: count }, (_, i) => Number((start + i * step).toPrecision(14)))
}

/** Apply a successful sample to a new project without moving any other axis. */
export function promote(base: BuilderState, target: Target, value: number): BuilderState {
  const { parameter, face, row } = target
  const mechanical = { ...base.mechanical }
  if (parameter === 'f_ck_mpa') mechanical.materials = { ...mechanical.materials, f_ck_mpa: value }
  else {
    const rows = face && mechanical.reinforcement?.[face]
    if (!face || row == null || !rows?.[row]) throw new Error('Missing target row')
    const copy = [...rows]
    const source = rows[row]
    if (parameter === 'f_fu_mpa') {
      if (source.material?.type !== 'gfrp') throw new Error('Expected GFRP')
      copy[row] = { ...source, material: { ...source.material, f_fu_mpa: value } }
    } else copy[row] = { ...source, [parameter]: value }
    mechanical.reinforcement = { ...mechanical.reinforcement, [face]: copy }
  }
  return { ...base, mechanical, report: undefined }
}

export function timeLabel(f: Failure | null, es: boolean) {
  if (!f) return es ? 'Sin demanda' : 'No demand'
  if (f.status === 'survived') return '> ' + f.through_min + ' min'
  if (f.status === 'fire_not_completed') return es ? 'Incendio no completado' : 'Fire not completed'
  if ('minute' in f) return f.minute.toFixed(2) + ' min'
  return es ? 'Indeterminado' : 'Indeterminate'
}

export function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.download = name
  link.href = url
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 10000)
}

export function csv(rows: unknown[][]) {
  // Spreadsheets run quoted text starting with these as a formula; a leading ' keeps it text. Numbers stay as they are.
  const text = (x: unknown) => (typeof x === 'string' && /^[=+\-@\t\r]/.test(x) ? "'" + x : String(x ?? ''))
  return rows.map((row) => row.map((x) => '"' + text(x).replaceAll('"', '""') + '"').join(',')).join('\r\n')
}

export function modeLabel(mode: string | null | undefined, es: boolean) {
  if (!es) return mode ?? '—'
  return mode === 'flexure' ? 'flexión' : mode === 'shear' ? 'cortante' : mode === 'both' ? 'ambos' : '—'
}

/** Override only GFRP materials on a private copy for the two minute traces. */
export function modelInput(json: string, model: 'bisby' | 'saafi') {
  const project = JSON.parse(json)
  const r = project.reinforcement
  for (const item of [...(r.bottom ?? []), ...(r.top ?? []), r.stirrups]) {
    if (item?.material.type === 'gfrp') item.material.model = model
  }
  return JSON.stringify(project)
}
