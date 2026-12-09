import { describe, expect, it } from 'vitest'
import nodesCsv from './fixtures/cli_beam_nodes_60.csv?raw'
import core from './fixtures/core_iso500_60.json'
import { parseCliCsv } from './fixtures/csv'
import { rectMesh } from './fixtures/mesh'
import tee from './fixtures/core_tee_60.json'
import { ISO_LEVELS, isoLines, isoPolylines, isotherm, labelPoint, placeLabels } from './isotherms'

const EPS = 1e-12
type Seg = [number, number, number, number]
const segs = (flat: number[]): Seg[] =>
  Array.from({ length: flat.length / 4 }, (_, k) => flat.slice(4 * k, 4 * k + 4) as Seg)
const len = (s: Seg) => Math.hypot(s[0] - s[2], s[1] - s[3])
const total = (flat: number[]) => segs(flat).reduce((a, s) => a + len(s), 0)

/** Field `f(x, y)` on the nx x ny grid of a b x h rectangle, node id j*(nx+1)+i. */
function grid(nx: number, ny: number, b: number, h: number, f: (x: number, y: number) => number) {
  const out: number[] = []
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) out.push(f((i * b) / nx, (j * h) / ny))
  return out
}

describe('isotherm vs the Rust core', () => {
  // Both sides use the SAME numbers: the core fixture is computed on the field
  // rounded to 3 decimals, exactly as the CLI prints it, so the JS input is the CLI
  // node CSV parsed to f64 (not f32). Segments then agree to rounding noise.
  it('500 °C at 60 min equals the core fixture (unordered segment sets)', () => {
    const nodes = parseCliCsv(nodesCsv).filter((r) => r.time === 60)
    const nx = 30, ny = 60, b = 0.3, h = 0.6
    expect(nodes).toHaveLength((nx + 1) * (ny + 1))
    nodes.forEach((r, k) => {
      expect(r.x / 1000).toBeCloseTo(((k % (nx + 1)) * b) / nx, 9)
      expect(r.y / 1000).toBeCloseTo((Math.floor(k / (nx + 1)) * h) / ny, 9)
    })
    const js = segs(isotherm(nodes.map((r) => r.t), rectMesh(nx, ny, b, h), 500))
    const want = core.segments as Seg[]
    expect(want.length).toBeGreaterThan(20)
    expect(js).toHaveLength(want.length)
    // Orientation of a segment is not part of the contract: compare as endpoint sets.
    const same = (a: Seg, c: Seg, flip: boolean) => {
      const d = flip ? [c[2], c[3], c[0], c[1]] : c
      return a.every((v, i) => Math.abs(v - d[i]) < 1e-6)
    }
    const left = [...want]
    for (const s of js) {
      const k = left.findIndex((c) => same(s, c, false) || same(s, c, true))
      expect(k, `no match for ${s}`).toBeGreaterThanOrEqual(0)
      left.splice(k, 1)
    }
    expect(left).toHaveLength(0)
  })
})

describe('isotherm on the T section vs the Rust core', () => {
  it('500 °C at 60 min equals the core segments, in the same order', () => {
    const mesh = { nodes: tee.nodes, triangles: tee.triangles }
    const js = isotherm(tee.frame, mesh, 500)
    expect(tee.iso500.length).toBeGreaterThan(40)
    expect(js).toHaveLength(tee.iso500.length)
    js.forEach((v, i) => expect(Math.abs(v - tee.iso500[i]), `value ${i}`).toBeLessThan(EPS))
  })
})

describe('isotherm (port of contour.rs tests)', () => {
  it('linear field gives a straight line', () => {
    const f = grid(6, 10, 0.3, 0.5, (x) => 20 + 2000 * x)
    const s = isotherm(f, rectMesh(6, 10, 0.3, 0.5), 500)
    expect(s.length).toBeGreaterThan(0)
    for (let i = 0; i < s.length; i += 2) expect(Math.abs(s[i] - 0.24)).toBeLessThan(EPS)
    expect(Math.abs(total(s) - 0.5)).toBeLessThan(EPS)
  })

  it('level hitting nodes exactly: no zero-length or duplicate segments', () => {
    const f = grid(6, 10, 0.3, 0.5, (x) => 1000 * x)
    const s = segs(isotherm(f, rectMesh(6, 10, 0.3, 0.5), 250))
    expect(Math.abs(s.reduce((a, c) => a + len(c), 0) - 0.5)).toBeLessThan(EPS)
    const same = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < EPS)
    s.forEach((a, i) => {
      expect(len(a)).toBeGreaterThan(EPS)
      for (const c of s.slice(0, i)) {
        expect(same(a, c) || same(a, [c[2], c[3], c[0], c[1]])).toBe(false)
      }
    })
  })

  it('no crossing gives empty (level outside the range)', () => {
    expect(isotherm(grid(6, 10, 0.3, 0.5, () => 20), rectMesh(6, 10, 0.3, 0.5), 500)).toEqual([])
    expect(isotherm(grid(6, 10, 0.3, 0.5, (x) => 20 + 100 * x), rectMesh(6, 10, 0.3, 0.5), 500)).toEqual([])
  })

  it('diagonal field', () => {
    const f = grid(8, 8, 1, 1, (x, y) => x + y)
    const s = isotherm(f, rectMesh(8, 8, 1, 1), 0.9)
    expect(s.length).toBeGreaterThan(0)
    for (let i = 0; i < s.length; i += 4) {
      expect(Math.abs(s[i] + s[i + 1] - 0.9)).toBeLessThan(EPS)
      expect(Math.abs(s[i + 2] + s[i + 3] - 0.9)).toBeLessThan(EPS)
    }
    expect(Math.abs(total(s) - 0.9 * Math.SQRT2)).toBeLessThan(1e-9)
  })

  it('plateau edge is not duplicated', () => {
    const f = new Array<number>(6).fill(0)
    f[1] = 500
    f[4] = 500
    const s = isotherm(f, rectMesh(2, 1, 2, 1), 500)
    expect(s).toHaveLength(4)
    expect(Math.abs(total(s) - 1)).toBeLessThan(EPS)
  })

  it('tie rule: T >= level is hot', () => {
    // All nodes at the level are hot: nothing crosses.
    expect(isotherm([500, 500, 500, 500], rectMesh(1, 1, 1, 1), 500)).toEqual([])
    // Node 0 alone at the level is hot, the rest cold: crossings collapse onto node 0
    // (zero length), so no segment is emitted.
    expect(isotherm([500, 0, 0, 0], rectMesh(1, 1, 1, 1), 500)).toEqual([])
  })
})

describe('polylines and labels', () => {
  it('a straight isotherm chains into one polyline and gets one label at its middle', () => {
    const f = grid(6, 10, 0.3, 0.5, (x) => 20 + 2000 * x)
    const lines = isoPolylines(f, rectMesh(6, 10, 0.3, 0.5), 500)
    expect(lines).toHaveLength(1)
    const label = labelPoint(lines[0], 0.3, 0.5)
    expect(label?.[0]).toBeCloseTo(0.24, 9)
    expect(label?.[1]).toBeCloseTo(0.25, 6)
  })

  it('polylines shorter than 8 % of min(b, h) get no label', () => {
    expect(labelPoint([0, 0, 0.02, 0], 1, 1)).toBeNull()
    expect(labelPoint([0, 0, 0.1, 0], 1, 1)).not.toBeNull()
  })

  it('isoLines only returns levels that cross the field', () => {
    const f = grid(6, 10, 0.3, 0.5, (x) => 20 + 2000 * x) // 20..620 °C
    expect(isoLines(f, rectMesh(6, 10, 0.3, 0.5)).map((l) => l.level)).toEqual(ISO_LEVELS.filter((l) => l < 620))
  })

  describe('placeLabels', () => {
    // Nested U shapes on a 0.3 x 0.6 m map drawn at 500 x 1000 px; U k opens upwards.
    const b = 0.3, h = 0.6, kx = 500 / b, ky = 1000 / h
    const us = [0.04, 0.07, 0.1, 0.13, 0.16, 0.19].map((m) => [m, 0.5, m, m, b - m, m, b - m, 0.5])
    const dist = (p: [number, number], q: [number, number]) => Math.hypot((p[0] - q[0]) * kx, (p[1] - q[1]) * ky)

    it('keeps nested U labels apart and inside the border', () => {
      const out = placeLabels(us, b, h, kx, ky)
      const got = out.filter((p): p is [number, number] => p !== null)
      expect(got.length).toBeGreaterThan(2)
      got.forEach((p, i) => {
        expect(p[0] * kx).toBeGreaterThanOrEqual(10)
        expect(p[0] * kx).toBeLessThanOrEqual(b * kx - 10)
        expect(p[1] * ky).toBeGreaterThanOrEqual(10)
        expect(p[1] * ky).toBeLessThanOrEqual(h * ky - 10)
        got.slice(i + 1).forEach((q) => expect(dist(p, q)).toBeGreaterThanOrEqual(16))
      })
    })

    it('keeps clear of avoid-points', () => {
      const first = placeLabels(us, b, h, kx, ky)[0]!
      const out = placeLabels(us, b, h, kx, ky, { avoid: [first] })
      expect(out[0] === null || dist(out[0], first) >= 16).toBe(true)
    })

    it('skips a label when nothing fits', () => {
      const tiny = [[0.001, 0.001, 0.002, 0.001, 0.002, 0.002, 0.001, 0.002]]
      expect(placeLabels(tiny, b, h, kx, ky, { margin: 10 })).toEqual([null])
      expect(placeLabels(us, b, h, kx, ky, { minDist: 1e6 }).filter((p) => p !== null)).toHaveLength(1)
    })

    it('is deterministic', () => {
      expect(placeLabels(us, b, h, kx, ky)).toEqual(placeLabels(us, b, h, kx, ky))
    })
  })
})
