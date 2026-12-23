import { fireName } from './projectV3'
import { useMemo } from 'react'
import { useT } from './i18n'
import { PIN_COLORS, pinLabel, type Pin } from './pins'
import { barLabel, type Bar } from './reinforcement'
import type { Report } from './report'
import { series } from './tt'
import type { SolverResult } from './types'

export function useTracking(r: SolverResult, report: Report, bars: Bar[], slab: boolean) {
  const t = useT()
  const pins = useMemo(
    () => report.pins.filter((p): p is Pin => !p.pending && (!p.bar || bars.length > 0)),
    [report.pins, bars],
  )
  const curves = useMemo(
    () => [
      {
        label: t.gas.replace('{fire}', fireName[r.metadata.fire]),
        color: '#c2410c',
        dashed: true,
        values: r.metadata.gas_c,
      },
      ...pins.flatMap((p) => {
        const values = series(r.frames, r, r.minutes, p.x / 1000, p.y / 1000)
        const label = p.bar ? barLabel(p.bar, t.editor) : pinLabel(slab ? t.ttPointY : t.ttPoint, p)
        return values ? [{ label, color: PIN_COLORS[p.color], values }] : []
      }),
    ],
    [pins, r, slab, t],
  )
  return { pins, curves }
}
