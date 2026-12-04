/**
 * Isotherm extraction on the solver mesh: a TypeScript port of
 * `crates/core/src/contour.rs` (marching triangles), run on the visible frame so
 * the UI can draw any level without asking the solver. Lengths in metres [m].
 */
import { chainSegments } from './field'

/** Isotherm levels drawn by the map [°C]. */
export const ISO_LEVELS = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000]

/**
 * Segments of the isoline `frame = level` over the `nx` x `ny` rectangle mesh of
 * `b` x `h` [m], flat `[x1,y1,x2,y2,…]`. Same rules as the Rust version:
 * cells split as `Mesh::rectangle` ([n0,n1,n3], [n0,n3,n2]); a node is hot if
 * `T >= level`; an edge is crossed when its nodes differ in class; the crossing is
 * the linear interpolation along the edge; zero-length segments (< 1e-12) are
 * skipped; a segment lying on a mesh edge (both ends are nodes at `level`) is
 * emitted once. The crossing is computed from the lower node id so both triangles
 * sharing an edge get bit-identical points (needed to chain polylines).
 */
export function isotherm(
  frame: ArrayLike<number>,
  nx: number,
  ny: number,
  b: number,
  h: number,
  level: number,
): number[] {
  const w = nx + 1
  const out: number[] = []
  const seen = new Set<number>()
  const x = (id: number) => ((id % w) * b) / nx
  const y = (id: number) => (Math.floor(id / w) * h) / ny
  const tri = (n0: number, n1: number, n2: number) => {
    const pts: number[][] = []
    const ids: (number | null)[] = []
    for (const [a, c] of [[n0, n1], [n1, n2], [n2, n0]]) {
      if (frame[a] >= level === frame[c] >= level) continue
      const [i, j] = a < c ? [a, c] : [c, a]
      const s = (level - frame[i]) / (frame[j] - frame[i])
      ids.push(frame[i] === level ? i : frame[j] === level ? j : null)
      pts.push([x(i) + s * (x(j) - x(i)), y(i) + s * (y(j) - y(i))])
    }
    if (pts.length !== 2) return
    const [p, q] = pts
    if (Math.abs(p[0] - q[0]) <= 1e-12 && Math.abs(p[1] - q[1]) <= 1e-12) return
    const [m, n] = ids
    if (m !== null && n !== null) {
      const key = Math.min(m, n) * w * (ny + 1) + Math.max(m, n)
      if (seen.has(key)) return
      seen.add(key)
    }
    out.push(p[0], p[1], q[0], q[1])
  }
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i < nx; i++) {
      const n0 = j * w + i
      const n1 = n0 + 1
      const n2 = n0 + w
      const n3 = n2 + 1
      tri(n0, n1, n3)
      tri(n0, n3, n2)
    }
  }
  return out
}

/** Chained polylines (flat `[x,y,…]` [m]) of one isotherm level. */
export function isoPolylines(
  frame: ArrayLike<number>,
  nx: number,
  ny: number,
  b: number,
  h: number,
  level: number,
): number[][] {
  const segs = isotherm(frame, nx, ny, b, h, level)
  return chainSegments(segs, 0, segs.length)
}

/** Length of a flat polyline [m]. */
function polyLength(p: number[]): number {
  let l = 0
  for (let i = 2; i < p.length; i += 2) l += Math.hypot(p[i] - p[i - 2], p[i + 1] - p[i - 1])
  return l
}

/** Fraction of min(b, h) below which a polyline gets no label. */
export const MIN_LABEL_FRACTION = 0.08

/**
 * Point at arc-length fraction `frac` (default the middle) of a polyline, interpolated
 * inside the segment that contains it. Polylines shorter than 8 % of min(b, h) get no
 * label (`null`), so tiny hot spots and corner fragments are not cluttered with text.
 */
export function labelPoint(p: number[], b: number, h: number, frac = 0.5): [number, number] | null {
  const total = polyLength(p)
  if (p.length < 4 || total < MIN_LABEL_FRACTION * Math.min(b, h)) return null
  let left = total * frac
  for (let i = 2; i < p.length; i += 2) {
    const d = Math.hypot(p[i] - p[i - 2], p[i + 1] - p[i - 1])
    if (left <= d && d > 0) {
      const f = left / d
      return [p[i - 2] + f * (p[i] - p[i - 2]), p[i - 1] + f * (p[i + 1] - p[i - 1])]
    }
    left -= d
  }
  return [p[p.length - 2], p[p.length - 1]]
}

/** Arc-length fractions tried, in order, for each label. */
const LABEL_FRACTIONS = [0.5, 0.35, 0.65, 0.2, 0.8, 0.1, 0.9]

/** Label placement options, in screen pixels. */
export interface PlaceOpts {
  /** Minimum distance between labels, and from avoid-points [px]. */
  minDist?: number
  /** Minimum distance from the map border [px]. */
  margin?: number
  /** Points to keep clear (pin markers), in map coordinates [m]. */
  avoid?: [number, number][]
}

/**
 * Collision-aware label placement. For each polyline (caller passes them in level
 * order) the candidates along it are tried at `LABEL_FRACTIONS`; the first one at least
 * `minDist` px from every placed label and avoid-point, and `margin` px inside the
 * `b` x `h` [m] map, wins. `null` when none fits or the polyline is too short.
 * Pure and deterministic. `pxPerUnitX/Y` convert metres to screen pixels.
 */
export function placeLabels(
  lines: number[][],
  b: number,
  h: number,
  pxPerUnitX: number,
  pxPerUnitY: number,
  opts: PlaceOpts = {},
): ([number, number] | null)[] {
  const { minDist = 16, margin = 10, avoid = [] } = opts
  const taken: [number, number][] = avoid.map(([x, y]) => [x * pxPerUnitX, y * pxPerUnitY])
  return lines.map((p) => {
    for (const f of LABEL_FRACTIONS) {
      const c = labelPoint(p, b, h, f)
      if (!c) return null // too short: no fraction will help
      const [px, py] = [c[0] * pxPerUnitX, c[1] * pxPerUnitY]
      const inside = px >= margin && px <= b * pxPerUnitX - margin && py >= margin && py <= h * pxPerUnitY - margin
      if (inside && taken.every(([x, y]) => Math.hypot(x - px, y - py) >= minDist)) {
        taken.push([px, py])
        return c
      }
    }
    return null
  })
}

/** All `ISO_LEVELS` that cross the frame, with their polylines (flat `[x,y,…]` [m]). */
export function isoLines(
  frame: ArrayLike<number>,
  nx: number,
  ny: number,
  b: number,
  h: number,
): { level: number; lines: number[][] }[] {
  return ISO_LEVELS.map((level) => ({ level, lines: isoPolylines(frame, nx, ny, b, h, level) })).filter(
    (l) => l.lines.length > 0,
  )
}
