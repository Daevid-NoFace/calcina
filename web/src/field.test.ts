import { describe, expect, it } from 'vitest'
import { chainSegments, sampleT3 } from './field'

describe('sampleT3', () => {
  it('is exact at the nodes', () => {
    const nx = 3, ny = 2, b = 3, h = 2
    const frame = Float32Array.from({ length: (nx + 1) * (ny + 1) }, (_, k) => k * 7 + 1)
    for (let j = 0; j <= ny; j++)
      for (let i = 0; i <= nx; i++)
        expect(sampleT3(frame, nx, ny, b, h, i, j)).toBeCloseTo(frame[j * (nx + 1) + i], 5)
  })

  it('uses the rising diagonal (not the other one, not bilinear)', () => {
    // Nodes: n0=(0,0) n1=(1,0) n2=(0,1) n3=(1,1); only n1 = 1.
    const frame = Float32Array.from([0, 1, 0, 0])
    expect(sampleT3(frame, 1, 1, 1, 1, 0.75, 0.25)).toBeCloseTo(0.5, 6)
  })

  it('reproduces a linear field at an interior point', () => {
    const nx = 4, ny = 3, b = 2, h = 1.5
    const f = (x: number, y: number) => 20 + 100 * x - 40 * y
    const frame = new Float32Array((nx + 1) * (ny + 1))
    for (let j = 0; j <= ny; j++)
      for (let i = 0; i <= nx; i++) frame[j * (nx + 1) + i] = f((i * b) / nx, (j * h) / ny)
    for (const [x, y] of [[0.77, 0.31], [1.6, 1.2], [0.2, 0.9]])
      expect(sampleT3(frame, nx, ny, b, h, x, y)).toBeCloseTo(f(x, y), 3)
  })
})

describe('chainSegments', () => {
  it('joins segments sharing an endpoint, whatever their orientation', () => {
    const flat = Float32Array.from([0, 0, 1, 0, 2, 0, 1, 0])
    const lines = chainSegments(flat, 0, 8)
    expect(lines).toHaveLength(1)
    expect(lines[0]).toHaveLength(6)
    expect([lines[0].slice(0, 2), lines[0].slice(4)].sort()).toEqual([[0, 0], [2, 0]])
  })

  it('closes a loop into one polyline with equal first and last points', () => {
    const flat = Float32Array.from([0, 0, 1, 0, 1, 1, 1, 0, 1, 1, 0, 1, 0, 1, 0, 0])
    const [line, ...rest] = chainSegments(flat, 0, 16)
    expect(rest).toHaveLength(0)
    expect(line).toHaveLength(10)
    expect(line.slice(0, 2)).toEqual(line.slice(-2))
  })

  it('keeps disjoint segments apart', () => {
    expect(chainSegments(Float32Array.from([0, 0, 1, 0, 5, 5, 6, 5]), 0, 8)).toHaveLength(2)
  })
})
