import type { Material } from './projectV3'
import type { BuilderState, Dict } from './builder'

export const faces = ['bottom', 'top'] as const
export type Face = typeof faces[number]
// Symbols survive immutable row edits but are never written to JSON.
export const rowId = Symbol('row')
export type Row = { material?: Material; n: number; diameter_mm: number; a_mm: number; [rowId]?: string }
export type Stirrups = { material?: Material; f_fb_mpa?: number; diameter_mm: number; spacing_mm: number; legs: number; cover_mm: number; theta_deg?: number }
export type Reinforcement = Partial<Record<Face, Row[]>> & { stirrups?: Stirrups }
export type Actions = { m_ed_fi_knm?: number; v_ed_fi_kn?: number }
export type MechanicalFields = {
  reinforcement?: Reinforcement
  materials?: {
    f_ck_mpa?: number
    f_yk_mpa?: number
    max_aggregate_mm?: number
    aggregate?: 'siliceous' | 'calcareous'
    steel?: 'hot_rolled' | 'cold_worked'
  }
  actions?: Actions
}

export const defaultStirrups: Stirrups = { diameter_mm: 8, spacing_mm: 150, legs: 2, cover_mm: 20, theta_deg: 45 }

export function rowsOf(r: Reinforcement = {}) {
  return faces.flatMap(face => (r[face] ?? []).map((row, i) => ({
    row, face, i, id: row[rowId] ?? face + i, path: `reinforcement.${face}[${i}]`,
  })))
}

let nextRowId = 0

export function identified(r: Reinforcement): Reinforcement {
  return Object.fromEntries(Object.entries(r).map(([k, v]) =>
    [k, Array.isArray(v) ? v.map(row => ({ ...row, [rowId]: row[rowId] ?? String(++nextRowId) })) : v]))
}

/** Mechanical centre and thermal interpolation coordinates [mm]. */
export interface Bar {
  key: string
  row: string
  index: number
  face: Face
  layer: number
  diameter: number
  x: number
  y: number
  sampleX: number
}

/** Canonical rational key, including the centre of single-bar rows. */
export function positionKey(index: number, count: number) {
  if (count === 1) return '1/2'
  let a = index, b = count - 1
  while (b) [a, b] = [b, a % b]
  return `${index / a}/${(count - 1) / a}`
}

/** Resolve a session key even when invalid spacing prevents WASM placement. */
export function barIndex(key: string, count: number): number | undefined {
  if (!Number.isInteger(count) || count < 1) return
  const fraction = key.slice(key.indexOf('/') + 1)
  const [a, b] = fraction.split('/').map(Number)
  const index = Math.round((a / b) * (count - 1))
  return positionKey(index, count) === fraction ? index : undefined
}

export function placedBars(r: Reinforcement | undefined, positions?: Float64Array): Bar[] {
  if (!positions?.length) return []
  let offset = 0
  return rowsOf(r).flatMap(({ row, id, face, i }) => Array.from({ length: row.n }, (_, index) => {
    const k = offset
    offset += 3
    return {
      key: id + '/' + positionKey(index, row.n), row: id, index, face, layer: i, diameter: row.diameter_mm,
      x: positions[k] * 1000, y: positions[k + 1] * 1000, sampleX: positions[k + 2] * 1000,
    }
  }))
}

export function barLabel(bar: Bar, t: Dict['editor']) {
  return `${t[bar.face]} · ${t.row} ${bar.layer + 1} · ${t.bar} ${bar.index + 1} · Ø${bar.diameter} mm`
}

/** A draft can fail layout checks, but must still be readable by the project parser. */
export function complete(m?: MechanicalFields): boolean {
  const values = [m?.materials, m?.actions, m?.reinforcement?.stirrups, ...rowsOf(m?.reinforcement).map(x => x.row)]
  return values.every(group => !group || Object.entries(group).every(([key, v]) => {
    if (v == null || typeof v === 'string') return true
    if (key === 'material') return Object.values(v).every(x => x == null || typeof x === 'string' || Number.isFinite(x))
    if (!Number.isFinite(v)) return false
    return !['legs', 'n'].includes(key) || (Number.isInteger(v) && v >= 0 && v <= 0xffffffff)
  }))
}

/** Suggest a free axis on the selected face. WASM validates the full layout before insertion. */
export function appendRow(
  mechanical: MechanicalFields,
  face: Face,
  accepts: (candidate: Reinforcement) => boolean,
  source?: Row,
  defaults = { n: 3, diameter_mm: 16 },
): Reinforcement | null {
  const layout = mechanical.reinforcement ?? {}
  const rows = layout[face] ?? []
  const { n, diameter_mm } = source ?? defaults
  const aggregate = mechanical.materials?.max_aggregate_mm ?? 20
  // Seed the search with the same clearances as clear_spacing in reinforcement.rs.
  const axes = new Set([40])
  for (const row of rows) {
    const clearance = Math.max(20, aggregate + 5, diameter_mm, row.diameter_mm)
    axes.add(Math.ceil(row.a_mm + (row.diameter_mm + diameter_mm) / 2 + clearance))
  }
  const candidates = [...axes].sort((a, b) => a - b)
  // Only adapt the default bar count. A duplicate must retain its properties.
  const counts = source ? [n] : Array.from({ length: n }, (_, i) => n - i)
  for (const count of counts) {
    for (const a_mm of candidates) {
      const row = { n: count, diameter_mm, a_mm, material: source?.material }
      const next = { ...layout, [face]: [...rows, row] }
      if (accepts(next)) return identified(next)
    }
  }
  return null
}

/** Try successively simpler layouts. Rust decides whether the whole section fits. */
export function example(s: BuilderState, accepts: (r: Reinforcement) => boolean): Reinforcement | null {
  const slab = s.template === 'slab'
  for (const [n, diameter_mm, a_mm] of [[slab ? 6 : 3, 16, 40], [2, 12, 30], [1, 10, 20], [1, 8, 10]]) {
    if (2 * a_mm >= Number(s.dims.h)) continue
    const bottom = [{ n, diameter_mm, a_mm }]
    const top = [{ n: Math.min(n, 2), diameter_mm: Math.min(diameter_mm, 12), a_mm }]
    const stirrups = s.mechanical?.reinforcement?.stirrups
    const base = stirrups ? { stirrups } : {}
    const options: Reinforcement[] = [{ bottom, top, ...base }, { bottom, ...base }]
    if (!slab && !stirrups && a_mm === 40) options.unshift({ bottom, top, stirrups: defaultStirrups })
    for (const candidate of options) if (accepts(candidate)) return identified(candidate)
  }
  return null
}

/** Slab actions refer to a one-metre strip. The stored values are unchanged. */
export function actionUnits(slab: boolean) {
  return { m_ed_fi_knm: slab ? 'kN·m/m' : 'kN·m', v_ed_fi_kn: slab ? 'kN/m' : 'kN' }
}

export function fieldLabel(path: string, t: Dict['editor'], slab = false) {
  const row = /^reinforcement\.(bottom|top)\[(\d+)\](?:\.(\w+))?$/.exec(path)
  const label = (key: string) => {
    if (key === 'm_ed_fi_knm' || key === 'v_ed_fi_kn') return `${t[key]} [${actionUnits(slab)[key]}]`
    return t[key as keyof typeof t] ?? key
  }
  if (row) return [label(row[1]), t.row + ' ' + (Number(row[2]) + 1), row[3] && label(row[3])].filter(Boolean).join(' · ')
  return path.split('.').map(label).join(' · ')
}
