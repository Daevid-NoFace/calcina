import { useState } from 'react'
import type { BuilderState } from './builder'
import { rowsOf, type Bar, type Reinforcement, type Row } from './reinforcement'

type Layout = Pick<BuilderState, 'dims' | 'template'> & {
  materials: NonNullable<BuilderState['mechanical']>['materials']
  reinforcement: Reinforcement
  bars: Bar[]
}
export type ModelDraft = {
  bars: Bar[]
  row: Row
  id: string
  restored: Reinforcement
}

/** Restore only a single changed row. Bar positions belong to the same section and material inputs. */
export function recoverRow(last: Layout, state: BuilderState): ModelDraft | undefined {
  const current = state.mechanical?.reinforcement
  if (!current || last.dims !== state.dims || last.template !== state.template ||
      last.materials !== state.mechanical?.materials || last.reinforcement.stirrups !== current.stirrups) return
  const rows = rowsOf(current)
  const before = rowsOf(last.reinforcement)
  if (rows.length !== before.length || rows.some(({ id, path }, i) => id !== before[i].id || path !== before[i].path)) return
  const changed = before.filter(({ row }, i) => {
    const next = rows[i].row
    return next.n !== row.n || next.diameter_mm !== row.diameter_mm || next.a_mm !== row.a_mm
  })
  if (changed.length !== 1) return
  const { row, id, face, i } = changed[0]
  const restored = { ...current, [face]: current[face]!.map((other, j) => i === j ? row : other) }
  return { bars: last.bars, row, id, restored }
}

/** An opened project gets its own session. Never serialize the ghost drawing or the undo action. */
export function useModelDraft(state: BuilderState, bars: Bar[]) {
  const [last, remember] = useState<Layout>()
  const { reinforcement, materials } = state.mechanical ?? {}
  if (bars.length && reinforcement) {
    if (last?.bars !== bars || last.dims !== state.dims || last.materials !== materials) {
      remember({ dims: state.dims, template: state.template, materials, reinforcement, bars })
    }
    return
  }
  if (!last) return
  if (!reinforcement || !rowsOf(reinforcement).length) {
    remember(undefined)
    return
  }
  return recoverRow(last, state)
}
