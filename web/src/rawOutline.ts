import type { Template } from './builder'

/** Raw template outline [m] in the solver's vertex order (mirrors crates/core/src/section.rs). */
export function rawOutline(t: Template, d: Record<string, number>): number[] {
  const mm = (pts: number[][]) => pts.flat().map((v) => v / 1000)
  if (t === 'rect') return mm([[0, 0], [d.b, 0], [d.b, d.h], [0, d.h]])
  if (t === 'slab') return mm([[0, 0], [10, 0], [10, d.h], [0, d.h]])
  if (t === 'tee') {
    const [xl, xr, yu] = [(d.bf - d.bw) / 2, (d.bf + d.bw) / 2, d.h - d.hf]
    return mm([[xl, 0], [xr, 0], [xr, yu], [d.bf, yu], [d.bf, d.h], [0, d.h], [0, yu], [xl, yu]])
  }
  const xa = Math.max(d.bft, d.bfb) / 2
  const [xlb, xrb, xlt, xrt, xlw, xrw] = [xa - d.bfb / 2, xa + d.bfb / 2, xa - d.bft / 2, xa + d.bft / 2, xa - d.bw / 2, xa + d.bw / 2]
  const [y1, y2] = [d.hfb, d.h - d.hft]
  return y2 - y1 > 0
    ? mm([[xlb, 0], [xrb, 0], [xrb, y1], [xrw, y1], [xrw, y2], [xrt, y2], [xrt, d.h], [xlt, d.h], [xlt, y2], [xlw, y2], [xlw, y1], [xlb, y1]])
    : mm([[xlb, 0], [xrb, 0], [xrb, y1], [xrt, y1], [xrt, d.h], [xlt, d.h], [xlt, y1], [xlb, y1]])
}
