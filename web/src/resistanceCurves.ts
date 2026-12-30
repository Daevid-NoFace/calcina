import type { useT } from './i18n'
import { comparisons, directions, moment, shear, type Check, type Selection } from './resistance'

export type Curve = { label: string; color: string; values: (number | null)[]; dashed?: boolean }

export function resistanceCurves(check: Check, selection: Selection, t: ReturnType<typeof useT>['results']) {
  const duration = check.shear.points.length - 1
  const rows = comparisons(check, 0)
  const flex: Curve[] = []
  const force: Curve[] = [
    { label: t.shear, color: '#1d4ed8', values: check.shear.points.map((p) => shear(p.resistance_n)) },
  ]
  for (const dir of directions(selection, check)) {
    const sign = dir === 'sagging' ? ' (+)' : ' (−)'
    flex.push({
      label: '500 °C' + sign,
      color: '#1d4ed8',
      values: check.isotherm500.points.map((p) => moment(p[dir])),
    })
    if (check.zones) flex.push({
      label: t.zones + sign,
      color: '#0f766e',
      dashed: true,
      values: check.zones.points.map((p) => moment(p[dir])),
    })
  }
  for (const row of rows) {
    if (row.method === 'zones') continue
    const plot = row.method === 'shear' ? force : flex
    plot.push({
      label: t.action,
      color: '#c2410c',
      dashed: true,
      values: new Array(duration + 1).fill(row.action),
    })
  }
  const gaps =
    [...flex, ...force].some((c) => c.values.includes(null)) ||
    rows.some((r) => r.failure.status === 'indeterminate')
  return { flex, force, gaps }
}
