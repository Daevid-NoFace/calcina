/**
 * Pure field helpers shared by the heat-map renderer and the tooltip.
 * A frame is the nodal temperature array [°C] of one minute, node id
 * `j*(nx+1)+i` at `x = i·b/nx`, `y = j·h/ny` (y up), as produced by the solver.
 */

/**
 * Temperature [°C] at (x, y) [same unit as b, h] by linear (T3) interpolation.
 * Each cell is split by its rising diagonal n0-n3 (same as `Mesh::rectangle`),
 * so the result matches what the FEM solver actually computed.
 */
export function sampleT3(
  frame: Float32Array,
  nx: number,
  ny: number,
  b: number,
  h: number,
  x: number,
  y: number,
): number {
  const fx = Math.min(Math.max((x / b) * nx, 0), nx)
  const fy = Math.min(Math.max((y / h) * ny, 0), ny)
  const i = Math.min(Math.floor(fx), nx - 1)
  const j = Math.min(Math.floor(fy), ny - 1)
  const u = fx - i
  const v = fy - j
  const w = nx + 1
  const t0 = frame[j * w + i]
  const t1 = frame[j * w + i + 1]
  const t2 = frame[(j + 1) * w + i]
  const t3 = frame[(j + 1) * w + i + 1]
  // u >= v: triangle n0,n1,n3; otherwise n0,n3,n2.
  return u >= v ? t0 + u * (t1 - t0) + v * (t3 - t1) : t0 + u * (t3 - t2) + v * (t2 - t0)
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
