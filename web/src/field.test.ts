import { describe, expect, it } from 'vitest'
import { chainSegments, colorOf, type Mesh, rasterize, sampleAt } from './field'
import tee from './fixtures/core_tee_60.json'
import { rectMesh } from './fixtures/mesh'
import nodesCsv from './fixtures/cli_beam_nodes_60.csv?raw'
import pointsCsv from './fixtures/cli_beam_points_60.csv?raw'
import { parseCliCsv } from './fixtures/csv'

describe('sampleAt on a rectangle mesh', () => {
  it('is exact at the nodes', () => {
    const nx = 3, ny = 2, b = 3, h = 2
    const mesh = rectMesh(nx, ny, b, h)
    const frame = Float32Array.from({ length: (nx + 1) * (ny + 1) }, (_, k) => k * 7 + 1)
    for (let j = 0; j <= ny; j++)
      for (let i = 0; i <= nx; i++)
        expect(sampleAt(mesh, frame, i, j)).toBeCloseTo(frame[j * (nx + 1) + i], 5)
  })

  it('uses the rising diagonal (not the other one, not bilinear)', () => {
    // Nodes: n0=(0,0) n1=(1,0) n2=(0,1) n3=(1,1); only n1 = 1.
    const frame = Float32Array.from([0, 1, 0, 0])
    expect(sampleAt(rectMesh(1, 1, 1, 1), frame, 0.75, 0.25)).toBeCloseTo(0.5, 6)
  })

  it('reproduces a linear field at an interior point', () => {
    const nx = 4, ny = 3, b = 2, h = 1.5
    const mesh = rectMesh(nx, ny, b, h)
    const f = (x: number, y: number) => 20 + 100 * x - 40 * y
    const frame = new Float32Array((nx + 1) * (ny + 1))
    for (let j = 0; j <= ny; j++)
      for (let i = 0; i <= nx; i++) frame[j * (nx + 1) + i] = f((i * b) / nx, (j * h) / ny)
    for (const [x, y] of [[0.77, 0.31], [1.6, 1.2], [0.2, 0.9]])
      expect(sampleAt(mesh, frame, x, y)).toBeCloseTo(f(x, y), 3)
  })

  it('returns null outside and finds the boundary', () => {
    const mesh = rectMesh(2, 2, 1, 1)
    const frame = new Float32Array(9).fill(5)
    expect(sampleAt(mesh, frame, 1.01, 0.5)).toBeNull()
    expect(sampleAt(mesh, frame, 0.5, -0.01)).toBeNull()
    expect(sampleAt(mesh, frame, 1, 1)).toBeCloseTo(5, 6)
  })
})

describe('sampleAt vs the CLI', () => {
  // CLI nodes are printed with 3 decimals (±5e-4) and so are the CLI points (±5e-4):
  // together with the f32 frame this stays well under 2e-3 °C.
  it('matches the CLI interpolated points at 60 min (incl. off-node points)', () => {
    const frame = Float32Array.from(parseCliCsv(nodesCsv).filter((r) => r.time === 60).map((r) => r.t))
    const mesh = rectMesh(30, 60, 300, 600)
    const points = parseCliCsv(pointsCsv).filter((r) => r.time === 60)
    expect(points.length).toBeGreaterThanOrEqual(20)
    for (const p of points) {
      const got = sampleAt(mesh, frame, p.x, p.y)
      expect(got, `(${p.x}, ${p.y})`).not.toBeNull()
      expect(Math.abs(got! - p.t), `(${p.x}, ${p.y})`).toBeLessThan(2e-3)
    }
  })
})

describe('rasterize', () => {
  it('leaves no seams: centres on shared diagonals and grid lines are all painted', () => {
    // 2x2 cells over 4x4 units: with 8x8 px the centres (0.25 + 0.5k) hit the grid lines x, y = 1, 2, 3
    // and the diagonals x = y; 4x4 and 16x16 too (x = 0.5, 1.5, …; 1.0, 2.0, …).
    const mesh = rectMesh(2, 2, 4, 4)
    const frame = new Float32Array(9).fill(300)
    for (const [pw, ph] of [[8, 8], [4, 4], [16, 16], [6, 6]]) {
      const px = rasterize(mesh, frame, 4, 4, pw, ph)
      expect(px.every((v) => v >>> 24 === 255), `${pw}x${ph}`).toBe(true)
    }
  })

  it('equals a per-pixel sampleAt loop on the CLI beam at 60 min', () => {
    const mesh = rectMesh(30, 60, 0.3, 0.6)
    const frame = Float32Array.from(parseCliCsv(nodesCsv).filter((r) => r.time === 60).map((r) => r.t))
    const [pw, ph] = [150, 300]
    const px = rasterize(mesh, frame, 0.3, 0.6, pw, ph)
    let bad = 0
    for (let j = 0; j < ph; j++)
      for (let i = 0; i < pw; i++) {
        const t = sampleAt(mesh, frame, ((i + 0.5) / pw) * 0.3, 0.6 * (1 - (j + 0.5) / ph))
        if (px[j * pw + i] !== colorOf(t!)) bad++
      }
    expect(bad).toBe(0)
  })
})

describe('T section (core_tee_60.json)', () => {
  const mesh: Mesh = { nodes: tee.nodes, triangles: tee.triangles }
  const frame = Float64Array.from(tee.frame)

  it('sampleAt matches Mesh::interpolate, null exactly where the core is null', () => {
    expect(tee.points.length).toBeGreaterThanOrEqual(20)
    for (const p of tee.points) {
      const got = sampleAt(mesh, frame, p.x, p.y)
      if (p.t === null) expect(got, `(${p.x}, ${p.y})`).toBeNull()
      else {
        expect(got, `(${p.x}, ${p.y})`).not.toBeNull()
        expect(Math.abs(got! - p.t), `(${p.x}, ${p.y})`).toBeLessThan(2e-3)
      }
    }
  })

  const [bb, hh] = [0.48, 0.48]
  const [pw, ph] = [96, 96]
  const px = rasterize(mesh, frame, bb, hh, pw, ph)
  // Pixel containing the point (x, y) [m].
  const at = (x: number, y: number) => px[Math.floor((1 - y / hh) * ph) * pw + Math.floor((x / bb) * pw)]

  it('rasterize leaves the void transparent and paints the section', () => {
    expect(at(0.05, 0.1) >>> 24).toBe(0)
    expect(at(0.43, 0.2) >>> 24).toBe(0)
    for (const [x, y] of [[0.24, 0.1], [0.1, 0.4], [0.4, 0.4], [0.2, 0.25]]) expect(at(x, y) >>> 24).toBe(255)
  })

  it('rasterize colours agree with sampleAt at pixel centres', () => {
    for (const [i, j] of [[48, 80], [30, 10], [10, 5], [70, 8]]) {
      const x = ((i + 0.5) / pw) * bb
      const y = hh * (1 - (j + 0.5) / ph)
      const t = sampleAt(mesh, frame, x, y)
      if (t === null) expect(px[j * pw + i] >>> 24).toBe(0)
      else expect(px[j * pw + i]).toBe(colorOf(t))
    }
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
