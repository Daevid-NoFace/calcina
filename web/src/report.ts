import type { Lang } from './i18n'
import type { TrackedPin } from './pins'
import { barIndex, positionKey, rowsOf, type Face, type Reinforcement } from './reinforcement'
import type { Direction } from './resistance'

type Annex = 'A' | 'B' | 'C' | 'D' | 'E' | 'F'
type Method = 'isotherm500' | 'zones' | 'shear'
type Identity = Partial<Record<'project' | 'element' | 'author' | 'notes', string>>

export interface Report {
  identity?: Identity
  language: Lang
  /** Shared thermal, resistance and report minute [min]. */
  minute: number
  directions: 'auto' | 'both'
  annexes: Annex[]
  methods: Method[]
  pins: TrackedPin[]
}

type SavedPin = { num: number; color: number } & (
  | { kind: 'point'; x_mm: number; y_mm: number }
  | { kind: 'bar'; face: Face; row: number; index: number }
)
export type ReportFile = Partial<Omit<Report, 'pins'>> & { pins?: SavedPin[] }

export function reportDirections(selection: Report['directions'], moment?: number): Direction[] {
  if (selection === 'both' || !moment) return ['sagging', 'hogging']
  return [moment > 0 ? 'sagging' : 'hogging']
}

/** Resolve file indices against freshly identified rows, even in a draft.
 * WASM supplies actual bar coordinates once the layout becomes valid. */
export function readReport(file: ReportFile, duration: number, language: Lang, reinforcement?: Reinforcement): Report {
  const rows = rowsOf(reinforcement)
  const pins: TrackedPin[] = []
  for (const pin of file.pins ?? []) {
    const { num, color } = pin
    if (pin.kind === 'point') {
      pins.push({ id: num, num, color, x: pin.x_mm, y: pin.y_mm })
      continue
    }
    const row = rows.find(r => r.face === pin.face && r.i === pin.row)
    if (!row || pin.index >= row.row.n) continue
    const key = row.id + '/' + positionKey(pin.index, row.row.n)
    if (!pins.some(p => p.pending?.key === key)) {
      pins.push({ id: num, num, color, pending: { key, row: row.id } })
    }
  }
  return {
    identity: file.identity ?? undefined,
    language: file.language ?? language,
    minute: Math.min(file.minute ?? 60, duration),
    directions: file.directions ?? 'auto',
    annexes: [...new Set<Annex>(file.annexes ?? ['A', 'B', 'C', 'D', 'E'])],
    methods: [...new Set<Method>(file.methods ?? ['isotherm500', 'zones', 'shear'])],
    pins,
  }
}

/** Persist only the user's selections. Session row IDs and computed coordinates stay local. */
export function writeReport(report: Report, reinforcement?: Reinforcement): ReportFile {
  const rows = rowsOf(reinforcement)
  const pins: SavedPin[] = []
  for (const pin of report.pins) {
    const { num, color } = pin
    const target = pin.pending ?? pin.bar
    if (target) {
      const row = rows.find(r => r.id === target.row)
      if (!row) continue
      const index = barIndex(target.key, row.row.n)
      if (index !== undefined) pins.push({ kind: 'bar', face: row.face, row: row.i, index, num, color })
    } else if (!pin.pending) {
      pins.push({ kind: 'point', x_mm: pin.x, y_mm: pin.y, num, color })
    }
  }
  const { identity, language, minute, directions, annexes, methods } = report
  return { identity, language, minute, directions, annexes, methods, pins }
}
