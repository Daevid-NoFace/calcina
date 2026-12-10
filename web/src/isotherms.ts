/**
 * Isotherm extraction on the solver mesh (any T3 mesh): a TypeScript port of
 * `crates/core/src/contour.rs` (marching triangles), run on the visible frame so
 * the UI can draw any level without asking the solver. Lengths in metres [m].
 */
import { chainSegments, type Mesh } from './field'

/** Isotherm levels drawn by the map [°C]. */
export const ISO_LEVELS = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000]

/**
 * Segments of the isoline `frame = level` over `mesh`, flat `[x1,y1,x2,y2,…]` [m].
 * Port of `contour.rs` (same rules, not bit-exact): a node is hot if `T >= level`; an edge is crossed when
 * its nodes differ in class, so a triangle gives 0 or 2 crossings and at most one
 * segment; the crossing is the linear interpolation along the edge; zero-length
 * segments (< 1e-12) are skipped; a segment lying on a mesh edge (both ends are
 * nodes at `level`) is emitted once. The crossing is interpolated from the lower node
 * id so both triangles sharing an edge give the same point (needed to chain
 * polylines); the core uses triangle order, so results agree within ~1 ulp.
 */
export function isotherm(frame: ArrayLike<number>, mesh: Mesh, level: number): number[] {
  const { nodes: p, triangles: t } = mesh
  const out: number[] = []
  const seen = new Set<number>()
  const nn = p.length / 2
  for (let e = 0; e < t.length; e += 3) {
    const pts: number[][] = []
    const ids: (number | null)[] = []
    for (const [u, v] of [[t[e], t[e + 1]], [t[e + 1], t[e + 2]], [t[e + 2], t[e]]]) {
      if (frame[u] >= level === frame[v] >= level) continue
      const [i, j] = u < v ? [u, v] : [v, u]
      const s = (level - frame[i]) / (frame[j] - frame[i])
      ids.push(frame[i] === level ? i : frame[j] === level ? j : null)
      pts.push([p[2 * i] + s * (p[2 * j] - p[2 * i]), p[2 * i + 1] + s * (p[2 * j + 1] - p[2 * i + 1])])
    }
    if (pts.length !== 2) continue
    const [a, b] = pts
    if (Math.abs(a[0] - b[0]) <= 1e-12 && Math.abs(a[1] - b[1]) <= 1e-12) continue
    const [m, n] = ids
    if (m !== null && n !== null) {
      const key = Math.min(m, n) * nn + Math.max(m, n)
      if (seen.has(key)) continue
      seen.add(key)
    }
    out.push(a[0], a[1], b[0], b[1])
  }
  return out
}

/** Chained polylines (flat `[x,y,…]` [m]) of one isotherm level. */
export function isoPolylines(frame: ArrayLike<number>, mesh: Mesh, level: number): number[][] {
  const segs = isotherm(frame, mesh, level)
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
export function isoLines(frame: ArrayLike<number>, mesh: Mesh): { level: number; lines: number[][] }[] {
  return ISO_LEVELS.map((level) => ({ level, lines: isoPolylines(frame, mesh, level) })).filter(
    (l) => l.lines.length > 0,
  )
}
