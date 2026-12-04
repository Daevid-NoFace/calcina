import { describe, expect, it } from 'vitest'
import { gasIso834, series } from './tt'

describe('series', () => {
  const nx = 2, ny = 2, n = 9, minutes = 3
  // Frame m has every node at 20 + 100·m, so any point reads that value.
  const frames = Float32Array.from({ length: (minutes + 1) * n }, (_, k) => 20 + 100 * Math.floor(k / n))
  const s = series(frames, nx, ny, 0.3, 0.5, minutes, 0.11, 0.37)

  it('has minutes + 1 values and starts at 20 °C', () => {
    expect(s).toHaveLength(minutes + 1)
    expect(s[0]).toBe(20)
  })

  it('reads each frame', () => {
    s.forEach((v, m) => expect(v).toBeCloseTo(20 + 100 * m, 4))
  })
})

describe('gasIso834', () => {
  it('matches the ISO 834 curve', () => {
    expect(gasIso834(0)).toBe(20)
    expect(gasIso834(60)).toBeCloseTo(945.3, 1)
  })
})
