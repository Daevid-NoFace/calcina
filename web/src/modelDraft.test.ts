import { expect, it } from 'vitest'
import { buildProject, initialState, isSavable, projectToState, setDim, switchTemplate, thermalProject } from './builder'
import { recoverRow } from './modelDraft'
import { defaultStirrups, identified, placedBars, rowsOf } from './reinforcement'

const reinforcement = identified({
  bottom: [{ n: 3, diameter_mm: 16, a_mm: 40 }],
  top: [{ n: 2, diameter_mm: 12, a_mm: 40 }],
  stirrups: defaultStirrups,
})
const materials = { f_ck_mpa: 30 }
const positions = Float64Array.of(.04, .04, .04, .15, .04, .15, .26, .04, .26, .04, .46, .04, .26, .46, .26)
const last = { ...initialState, materials, reinforcement, bars: placedBars(reinforcement, positions) }
const changed = { ...reinforcement, bottom: [{ ...reinforcement.bottom![0], n: 8 }] }
const draft = { ...initialState, mechanical: { materials, reinforcement: changed } }

it('retains the invalid count in the project while offering the previous row and original bar positions', () => {
  const fix = recoverRow(last, draft)!
  expect(fix.id).toBe(rowsOf(reinforcement)[0].id)
  expect(fix.row.n).toBe(3)
  expect(fix.bars[1]).toMatchObject({ row: fix.id, x: 150, y: 40 })
  expect(fix.restored.top).toBe(changed.top)
  expect(fix.restored.bottom![0]).toBe(reinforcement.bottom![0])
  expect(isSavable(draft)).toBe(true)
  expect(JSON.parse(buildProject(draft)).reinforcement.bottom[0].n).toBe(8)
  expect(thermalProject(draft)).toBe(thermalProject({ ...draft, mechanical: { reinforcement: fix.restored } }))
})

it('allows recovery from an incomplete field while saving stays disabled', () => {
  const state = { ...draft, mechanical: { materials, reinforcement: { ...changed, bottom: [{ ...changed.bottom[0], n: NaN }] } } }
  expect(isSavable(state)).toBe(false)
  expect(recoverRow(last, state)?.row.n).toBe(3)
})

it('does not show stale bars after another project, layout or material change', () => {
  const next = (r: typeof reinforcement) => ({ ...draft, mechanical: { materials, reinforcement: r } })
  expect(recoverRow(last, projectToState(buildProject(draft)))).toBeUndefined()
  expect(recoverRow(last, setDim(draft, 'h', '510'))).toBeUndefined()
  expect(recoverRow(last, switchTemplate(draft, 'slab'))).toBeUndefined()
  expect(recoverRow(last, { ...draft, mechanical: { reinforcement: changed, materials: { f_ck_mpa: 35 } } })).toBeUndefined()
  expect(recoverRow(last, next({ ...changed, stirrups: undefined }))).toBeUndefined()
  expect(recoverRow(last, next({ ...changed, top: [] }))).toBeUndefined()
  expect(recoverRow(last, next({ ...changed, top: [{ ...changed.top![0], diameter_mm: 14 }] }))).toBeUndefined()
  expect(recoverRow(last, next({ ...changed, bottom: [{ n: 8, diameter_mm: 16, a_mm: 40 }] }))).toBeUndefined()
})
