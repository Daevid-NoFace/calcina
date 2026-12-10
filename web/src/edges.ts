/** Outline edges of a simulation result: exposure helpers for the results map. */

/** Edge `i` of a flat x,y outline, as [x1, y1, x2, y2]. */
const edge = (o: ArrayLike<number>, i: number): [number, number, number, number] => {
  const n = o.length / 2
  const j = (i + 1) % n
  return [o[2 * i], o[2 * i + 1], o[2 * j], o[2 * j + 1]]
}

export interface EdgeSeg {
  /** Exposure code of the edge: 0 fire, 2 adiabatic (ambient edges are not drawn). */
  exposure: number
  /** Endpoints in screen px, already offset outward for fire edges. */
  x1: number
  y1: number
  x2: number
  y2: number
}

/**
 * Screen-space segments for the fire bars and adiabatic lines of the results map. The outline
 * is counter-clockwise (x right, y up), so the outward normal of an edge (dx, dy) is (dy, -dx)/len,
 * which on screen (y down) is (dy, dx)/len. Fire edges move `gap` px outward; the scale maps
 * [m] to px so the bar thickness and gap stay constant at any size.
 */
export function edgeSegments(outline: ArrayLike<number>, exposure: ArrayLike<number>, sx: number, sy: number, height: number, gap: number): EdgeSeg[] {
  const out: EdgeSeg[] = []
  for (let i = 0; i < exposure.length; i++) {
    const e = exposure[i]
    if (e !== 0 && e !== 2) continue
    const [x1, y1, x2, y2] = edge(outline, i)
    const [ax, ay, bx, by] = [x1 * sx, height - y1 * sy, x2 * sx, height - y2 * sy]
    const [dx, dy] = [bx - ax, by - ay] // screen direction
    const len = Math.hypot(dx, dy)
    if (len < 1e-9) continue
    // Screen normal = (-dy, dx)/len (the model's (dy, -dx) after the y flip): points outward for a CCW outline.
    const [nx, ny] = e === 0 ? [(-dy / len) * gap, (dx / len) * gap] : [0, 0]
    out.push({ exposure: e, x1: ax + nx, y1: ay + ny, x2: bx + nx, y2: by + ny })
  }
  return out
}

/** True when a horizontal edge on the bottom face (y = 0) is exposed to fire. */
export function bottomExposed(outline: ArrayLike<number>, exposure: ArrayLike<number>): boolean {
  for (let i = 0; i < exposure.length; i++) {
    const [, y1, , y2] = edge(outline, i)
    if (exposure[i] === 0 && Math.abs(y1) < 1e-9 && Math.abs(y2) < 1e-9) return true
  }
  return false
}

/** True when the project JSON (the result's input) is a slab: its 10 mm strip is shown as a wide band. */
export function isSlab(projectJson: string): boolean {
  try {
    return 'slab' in (JSON.parse(projectJson) as { section: object }).section
  } catch {
    return false
  }
}

/** Width of the slab band on screen, as a multiple of its depth. */
export const SLAB_BAND = 3
