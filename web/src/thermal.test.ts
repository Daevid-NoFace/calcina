import { describe, expect, it } from 'vitest'
import { bubble, fieldSize, fitField, placeReading, sampleFrame } from './thermal'
import { rectMesh } from './fixtures/mesh'
import { placedBars } from './reinforcement'

describe('thermal drawing', () => {
  it.each([
    [848, 466, false, 228, 380],
    [732, 430, false, 210, 350],
    [390, 328, true, 144, 240],
    [1140, 704, false, 360, 600],
  ] as const)('fits B-01 in %i × %i with space for its dimensions and legend', (width, height, compact, W, H) => {
    const rect = fitField(width, height, compact, 300, 500)
    expect(rect).toMatchObject({ W, H, left: (width - W) / 2 })
    expect(rect.top).toBeGreaterThan(36)
    expect(width - rect.left - W).toBeGreaterThan(72)
  })

  it('keeps the aspect ratio of a T section on tablet and phone', () => {
    expect(fitField(732, 430, false, 480, 480)).toMatchObject({ W: 350, H: 350 })
    expect(fitField(390, 328, true, 480, 480)).toMatchObject({ W: 224, H: 224 })
  })

  it('uses the 10 mm mesh for slab temperatures, independent of the displayed band', () => {
    const outline = new Float64Array([0, 0, 0.01, 0, 0.01, 0.2, 0, 0.2])
    expect(fieldSize(outline, true, false)).toEqual({ bMm: 10, hMm: 200, wMm: 600 })
    expect(fieldSize(outline, true, true)).toEqual({ bMm: 10, hMm: 200, wMm: 1000 })
    const bars = placedBars({ bottom: [{ n: 1, diameter_mm: 12, a_mm: 50 }] }, new Float64Array([0.5, 0.05, 0.005]))
    const mesh = rectMesh(1, 1, 0.01, 0.2)
    const frames = new Float32Array([20, 20, 20, 20, 100, 100, 500, 500])
    const sample = sampleFrame({ ...mesh, frames }, 1, bars)
    expect(sample.lo).toBe(100)
    expect(sample.hi).toBe(500)
    expect(sample.samples[0].temp).toBeCloseTo(200)
  })

  it('keeps an edge reading clear of adjacent bars, a manual point and the left dimension', () => {
    const anchor = { x: 28, y: 322 }
    const avoid = [anchor, { x: 105, y: 322 }, { x: 182, y: 322 }, { x: 105, y: 175 }]
    const pos = placeReading(anchor, avoid, 210, 350, 130)!
    expect(pos.left).toBe(0)
    expect(pos.top + bubble.height).toBeLessThan(322 - 14)
    expect(pos.top).toBeGreaterThan(175 + 14)
  })

  it('prefers the footer to obscuring a dense layout', () => {
    const anchor = { x: 100, y: 100 }
    const avoid = [anchor, { x: 100, y: 40 }, { x: 100, y: 160 }]
    expect(placeReading(anchor, avoid, 200, 200, 0)).toBeUndefined()
  })

  it('uses the open space next to a T web for a point reading', () => {
    const anchor = { x: 175, y: 168 }
    const pos = placeReading(anchor, [anchor], 350, 350, 95, 233)!
    expect(pos.left).toBeGreaterThan(233)
    expect(pos.left + bubble.width).toBeLessThan(445)
    expect(pos.top + bubble.height / 2).toBe(anchor.y)
  })
})
