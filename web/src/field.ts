/**
 * Pure field helpers shared by the heat-map renderer, the tooltip and the T-t chart.
 * A frame is the nodal temperature array [°C] of one minute; the mesh is any T3
 * triangle mesh (flat `nodes` x,y [m], y up; flat `triangles` node ids, 3 each), as
 * produced by the solver. Nothing here assumes a rectangular grid.
 */

/** T3 mesh as it comes out of the solver: flat coordinates [m] and flat node ids. */
export interface Mesh {
  /** `x0, y0, x1, y1, …` [m] */
  nodes: ArrayLike<number>
  /** Node ids, 3 per triangle */
  triangles: ArrayLike<number>
}

/** A point located on the mesh: triangle index and barycentric weights (sum 1). */
export interface Loc {
  tri: number
  w: [number, number, number]
}

/**
 * Triangle containing (x, y) [m] and its barycentric weights, or `null` outside the
 * mesh. Exact port of Rust `Mesh::locate`: a point is inside when every weight is
 * >= -1e-12 (so shared edges, nodes and the boundary are found) and the FIRST
 * matching triangle wins. Linear scan: O(triangles) per query.
 * ponytail: bucket grid if point queries get slow (large meshes, M6); the raster
 * does not use it, it loops over triangles instead.
 */
export function locate(mesh: Mesh, x: number, y: number): Loc | null {
  const { nodes: p, triangles: t } = mesh
  for (let e = 0; e < t.length; e += 3) {
    const a = 2 * t[e], b = 2 * t[e + 1], c = 2 * t[e + 2]
    const x0 = p[a], y0 = p[a + 1], x1 = p[b], y1 = p[b + 1], x2 = p[c], y2 = p[c + 1]
    const det = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
    if (det === 0) continue
    const l0 = ((y1 - y2) * (x - x2) + (x2 - x1) * (y - y2)) / det
    const l1 = ((y2 - y0) * (x - x2) + (x0 - x2) * (y - y2)) / det
    const l2 = 1 - l0 - l1
    if (l0 >= -1e-12 && l1 >= -1e-12 && l2 >= -1e-12) return { tri: e / 3, w: [l0, l1, l2] }
  }
  return null
}

/** Value of the nodal `frame` at a located point: Σ wₖ·frame[nodeₖ]. */
export function evalAt(mesh: Mesh, frame: ArrayLike<number>, loc: Loc): number {
  const o = 3 * loc.tri
  const t = mesh.triangles
  return loc.w[0] * frame[t[o]] + loc.w[1] * frame[t[o + 1]] + loc.w[2] * frame[t[o + 2]]
}

/** Temperature [°C] at (x, y) [m] by T3 interpolation, `null` outside the section. */
export function sampleAt(mesh: Mesh, frame: ArrayLike<number>, x: number, y: number): number | null {
  const loc = locate(mesh, x, y)
  return loc && evalAt(mesh, frame, loc)
}

/**
 * Paints `frame` into a `pw` x `ph` pixel buffer covering the bbox `b` x `h` [m]
 * (packed little-endian RGBA via `colorOf`; alpha 0 where no triangle covers the
 * pixel centre, e.g. the void of a T). Pixel row `py` is at `y = h·(1 - (py+0.5)/ph)`
 * (canvas y down, mesh y up).
 *
 * Design: loop over TRIANGLES and visit only the pixels in each triangle's pixel
 * bbox, with a barycentric test at pixel centres (same -1e-12 tolerance as `locate`),
 * so the cost is O(pixels) in total whatever the triangle count. The per-pixel
 * alternative (`locate` for every pixel) is O(pixels · triangles). Pixels on a shared
 * edge are painted by both triangles with the same value up to rounding.
 */
export function rasterize(
  mesh: Mesh,
  frame: ArrayLike<number>,
  b: number,
  h: number,
  pw: number,
  ph: number,
): Uint32Array {
  const out = new Uint32Array(pw * ph)
  const { nodes: p, triangles: t } = mesh
  const sx = pw / b, sy = ph / h
  for (let e = 0; e < t.length; e += 3) {
    const [a, c, d] = [t[e], t[e + 1], t[e + 2]]
    const x0 = p[2 * a], y0 = p[2 * a + 1], x1 = p[2 * c], y1 = p[2 * c + 1], x2 = p[2 * d], y2 = p[2 * d + 1]
    const det = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
    if (det === 0) continue
    // Pixel-centre range: px centre (px+0.5)/sx in [xmin, xmax], py centre h - (py+0.5)/sy in [ymin, ymax].
    const pxLo = Math.max(0, Math.ceil(Math.min(x0, x1, x2) * sx - 0.5))
    const pxHi = Math.min(pw - 1, Math.floor(Math.max(x0, x1, x2) * sx - 0.5))
    const pyLo = Math.max(0, Math.ceil((h - Math.max(y0, y1, y2)) * sy - 0.5))
    const pyHi = Math.min(ph - 1, Math.floor((h - Math.min(y0, y1, y2)) * sy - 0.5))
    const [t0, t1, t2] = [frame[a], frame[c], frame[d]]
    for (let py = pyLo; py <= pyHi; py++) {
      const y = h - ((py + 0.5) / ph) * h
      for (let px = pxLo; px <= pxHi; px++) {
        const x = ((px + 0.5) / pw) * b
        const l0 = ((y1 - y2) * (x - x2) + (x2 - x1) * (y - y2)) / det
        const l1 = ((y2 - y0) * (x - x2) + (x0 - x2) * (y - y2)) / det
        const l2 = 1 - l0 - l1
        if (l0 >= -1e-12 && l1 >= -1e-12 && l2 >= -1e-12) out[py * pw + px] = colorOf(l0 * t0 + l1 * t1 + l2 * t2)
      }
    }
  }
  return out
}

/** Inferno control points (position 0..1, r, g, b), as in the approved mockup. */
const STOPS: [number, number, number, number][] = [
  [0, 0, 0, 4], [0.125, 27, 12, 65], [0.25, 74, 12, 107], [0.375, 120, 28, 109],
  [0.5, 165, 44, 96], [0.625, 207, 68, 70], [0.75, 237, 105, 37], [0.875, 251, 155, 6],
  [1, 252, 255, 164],
]

/** Fixed colour scale range [°C]. */
export const T_MIN = 20
export const T_MAX = 1200

/** CSS gradient (bottom to top) for the colour bar. */
export const COLORBAR_GRADIENT = `linear-gradient(to top, ${STOPS.map(
  ([p, r, g, b]) => `rgb(${r},${g},${b}) ${p * 100}%`,
).join(', ')})`

/** 256 packed little-endian RGBA pixels (alpha 255), built once. */
export const LUT = new Uint32Array(256).map((_, k) => {
  const u = k / 255
  let s = 0
  while (s < STOPS.length - 2 && u > STOPS[s + 1][0]) s++
  const [p0, ...c0] = STOPS[s]
  const [p1, ...c1] = STOPS[s + 1]
  const f = (u - p0) / (p1 - p0)
  const [r, g, b] = c0.map((c, n) => Math.round(c + f * (c1[n] - c)))
  return (0xff000000 | (b << 16) | (g << 8) | r) >>> 0
})

/** Packed colour for a temperature [°C] on the fixed 20-1200 scale. */
export function colorOf(t: number): number {
  const k = Math.round(((t - T_MIN) / (T_MAX - T_MIN)) * 255)
  return LUT[k < 0 ? 0 : k > 255 ? 255 : k]
}

/**
 * Chains the segments `flat[start..end)` (flat `[x1,y1,x2,y2,…]` [m]) into
 * polylines by joining coincident endpoints (tolerance 1e-9 m), in either
 * orientation. Each polyline is flat `[x,y,x,y,…]`; a closed loop repeats its
 * first point at the end.
 */
export function chainSegments(flat: ArrayLike<number>, start: number, end: number): number[][] {
  const key = (x: number, y: number) => `${Math.round(x * 1e9)},${Math.round(y * 1e9)}`
  const count = Math.max(0, Math.floor((end - start) / 4))
  const at = new Map<string, number[]>()
  const add = (k: string, s: number) => (at.get(k)?.push(s) ?? at.set(k, [s]))
  for (let s = 0; s < count; s++) {
    const o = start + 4 * s
    add(key(flat[o], flat[o + 1]), s)
    add(key(flat[o + 2], flat[o + 3]), s)
  }
  const used = new Array<boolean>(count).fill(false)
  // Extends from point (x, y) through unused segments; returns the points visited.
  const walk = (x: number, y: number): number[] => {
    const out: number[] = []
    for (;;) {
      const s = at.get(key(x, y))?.find((c) => !used[c])
      if (s === undefined) return out
      used[s] = true
      const o = start + 4 * s
      const forward = key(flat[o], flat[o + 1]) === key(x, y)
      ;[x, y] = forward ? [flat[o + 2], flat[o + 3]] : [flat[o], flat[o + 1]]
      out.push(x, y)
    }
  }
  const lines: number[][] = []
  for (let s = 0; s < count; s++) {
    if (used[s]) continue
    used[s] = true
    const o = start + 4 * s
    const ahead = walk(flat[o + 2], flat[o + 3])
    const back = walk(flat[o], flat[o + 1])
    const rev: number[] = []
    for (let i = back.length - 2; i >= 0; i -= 2) rev.push(back[i], back[i + 1])
    lines.push([...rev, flat[o], flat[o + 1], flat[o + 2], flat[o + 3], ...ahead])
  }
  return lines
}
