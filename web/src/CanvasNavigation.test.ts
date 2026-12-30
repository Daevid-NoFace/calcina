import { expect, it } from 'vitest'
import { moveView } from './CanvasNavigation'

const shifted = { x: 40, y: -20, zoom: 2 }

it('pans by screen pixels at any scale', () => {
  expect(moveView(shifted, 2, { x: 80, y: 10 }, { x: 50, y: 20 }))
    .toEqual({ x: 10, y: -10, zoom: 2 })
})

it('keeps the point under the cursor fixed even at zoom limits', () => {
  const cursor = { x: 140, y: 80 }
  expect(moveView(shifted, 10, cursor)).toEqual({ x: -110, y: -170, zoom: 5 })
  expect(moveView(shifted, .1, cursor)).toEqual({ x: 120, y: 60, zoom: .4 })
})

it('tracks a moving pinch midpoint and reverses the gesture', () => {
  const from = { x: 20, y: -30 }
  const to = { x: 50, y: 10 }
  const next = moveView(shifted, 4, from, to)
  expect(next).toEqual({ x: 90, y: 30, zoom: 4 })
  expect(moveView(next, 2, to, from)).toEqual(shifted)
})

it('resets magnification without losing the point at the center', () => {
  expect(moveView(shifted, 1)).toEqual({ x: 20, y: -10, zoom: 1 })
})
