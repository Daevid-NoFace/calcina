import { expect, it } from 'vitest'
import { placeEditor } from './editorPlacement'

const section = { left: 770, right: 1075, top: 145, bottom: 653 }
const bar = { left: 912, right: 932, top: 602, bottom: 622 }
const panel = { width: 360, height: 365 }
const viewport = { width: 1917, height: 934 }

it('keeps the editor outside the section and points to the selected bar', () => {
  const pos = placeEditor(section, bar, panel, viewport)!
  expect(pos.left).toBe(section.right + 22)
  expect(pos.endX).toBe(0)
  expect(pos.top + pos.endY).toBeLessThan(bar.top)
  const left = placeEditor(section, { ...bar, left: 800, right: 820 }, panel, viewport)!
  expect(left.left + panel.width).toBe(section.left - 22)
  expect(left.endX).toBe(panel.width)
})

it('flips sides when space is limited and keeps a tall editor in view', () => {
  const pos = placeEditor(section, bar, { ...panel, height: 670 }, { width: 1300, height: 720 })!
  expect(pos.left + panel.width).toBeLessThan(section.left)
  expect(pos.top).toBeGreaterThanOrEqual(14)
  expect(pos.top + 670).toBeLessThanOrEqual(706)
})

it('preserves the selected bar on narrow screens and uses the mobile sheet at 700px', () => {
  const narrow = { ...section, left: 230, right: 530 }
  const rightBar = { ...bar, left: 490, right: 510 }
  const pos = placeEditor(narrow, rightBar, panel, { ...viewport, width: 760 })!
  expect(pos.left + panel.width).toBeLessThan(rightBar.left)
  expect(placeEditor(narrow, rightBar, panel, { ...viewport, width: 700 })).toBeUndefined()
})
