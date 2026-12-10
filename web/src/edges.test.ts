import { describe, expect, it } from 'vitest'
import { bottomExposed, edgeSegments } from './edges'

// 2 m x 1 m rectangle [m], CCW from the origin: bottom, right, top, left.
const rect = [0, 0, 2, 0, 2, 1, 0, 1]

describe('edgeSegments', () => {
  it('offsets fire bars 4 px outward, in screen space', () => {
    // 100 px per m, canvas height 100.
    const s = edgeSegments(rect, [0, 0, 1, 0], 100, 100, 100, 4)
    expect(s).toHaveLength(3) // top is ambient
    expect(s[0]).toMatchObject({ y1: 104, y2: 104, x1: 0, x2: 200 }) // bottom: 4 px below
    expect(s[1]).toMatchObject({ x1: 204, x2: 204 }) // right: 4 px to the right
    expect(s[2]).toMatchObject({ x1: -4, x2: -4 }) // left: 4 px to the left
  })

  it('draws adiabatic edges on the edge itself', () => {
    const [s] = edgeSegments(rect, [1, 2, 1, 1], 100, 100, 100, 4)
    expect(s).toEqual({ exposure: 2, x1: 200, y1: 100, x2: 200, y2: 0 })
  })
})

describe('bottomExposed', () => {
  it('looks at the edge on y = 0', () => {
    expect(bottomExposed(rect, [0, 1, 1, 1])).toBe(true)
    expect(bottomExposed(rect, [1, 0, 0, 0])).toBe(false)
  })
})
