import type { AciCheck } from './AciPanel'
import { moment, shear, type Check, type Failure } from './resistance'
import type { ThermalMetadata } from './types'

export type Mechanical = Check | AciCheck
export interface Series {
  id: 'sagging' | 'hogging' | 'shear'
  values: (number | null)[]
  demand?: number
  failure?: Failure
}

/** Use the checked direction, or show both capacities if there is no bending demand. */
export function histories(check: Mechanical): Series[] {
  const flex = 'flexure' in check ? check.flexure : check.isotherm500
  const d = flex.demand
  const directions = d.status === 'checked' ? [d.bending] : (['sagging', 'hogging'] as const)
  const rows: Series[] = directions.map((id) => ({
    id,
    values: flex.points.map((p) => moment(p[id])),
    ...(d.status === 'checked' && { demand: d.demand_knm, failure: d.failure }),
  }))
  const v = check.shear
  if (v)
    rows.push({
      id: 'shear',
      values: v.points.map((p) => shear(p.resistance_n)),
      demand: v.demand_kn || undefined,
      failure: v.failure ?? undefined,
    })
  if (!v && 'times' in check && check.times.shear) {
    rows.push({
      id: 'shear',
      values: flex.points.map(() => null),
      demand: check.actions.v_ed_fi_kn,
      failure: check.times.shear,
    })
  }
  return rows
}

export function crossing(row: Series) {
  return row.failure && 'minute' in row.failure ? row.failure.minute : Infinity
}

/** Keep an earlier gap from being presented as a verified interval. */
export function governingSeries(rows: Series[]) {
  const first = Math.min(...rows.map(crossing))
  return (
    rows.find((r) => r.failure?.status === 'indeterminate' && r.failure.first_unknown_min - 1 < first) ??
    rows.find((r) => Number.isFinite(first) && crossing(r) === first) ??
    rows.find((r) => r.failure?.status === 'fire_not_completed') ??
    rows.find((r) => r.failure)
  )
}

export function milestones(meta: ThermalMetadata, row?: Series) {
  const end = meta.gas_c.length - 1
  const events: { time: number; kind: 'peak' | 'ambient' | 'before' | 'failure' | 'minimum' | 'recovery' | 'end' }[] = [
    { time: end, kind: 'end' },
  ]
  const a = meta.annex_a
  if (a && a.peak_min <= end) events.push({ time: a.peak_min, kind: 'peak' })
  if (a && a.cooling_end_min <= end) events.push({ time: a.cooling_end_min, kind: 'ambient' })
  if (row) {
    const time = crossing(row)
    if (time <= end) {
      if (time > 0) events.push({ time: Math.ceil(time) - 1, kind: 'before' })
      events.push({ time, kind: 'failure' })
      const demand = Math.abs(row.demand ?? 0)
      const recovery = row.values.findIndex((v, i) => i > time && v != null && Math.abs(v) > demand)
      if (recovery >= 0) events.push({ time: recovery, kind: 'recovery' })
    }
    const magnitudes = row.values.map((v) => (v == null ? Infinity : Math.abs(v)))
    const min = magnitudes.indexOf(Math.min(...magnitudes))
    if (min > 0 && min < end && !magnitudes.includes(Infinity)) events.push({ time: min, kind: 'minimum' })
  }
  return events.sort((x, y) => x.time - y.time)
}
