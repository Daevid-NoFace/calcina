import { isotherm } from './isotherms'
import type { SolverResult } from './types'

/** Take maxima at nodes before interpolation. Never include a future sample. */
export function damageAt(r: SolverResult, minute: number) {
  const { nodes, triangles, frames } = r
  const n = nodes.length / 2
  const peak = frames.slice(0, n)
  for (let offset = n; offset <= minute * n; offset += n) {
    for (let i = 0; i < n; i++) peak[i] = Math.max(peak[i], frames[offset + i])
  }
  const lines = isotherm(peak, r, 500)
  let outline = '',
    area = ''
  for (let k = 0; k < lines.length; k += 4)
    outline += 'M' + lines[k] + ' ' + lines[k + 1] + 'L' + lines[k + 2] + ' ' + lines[k + 3]
  // Clip each T3 to the hot half-plane, including fully damaged triangles.
  for (let k = 0; k < triangles.length; k += 3) {
    let path = ''
    for (let j = 0; j < 3; j++) {
      const i = triangles[k + j],
        next = triangles[k + ((j + 1) % 3)]
      const x = nodes[2 * i],
        y = nodes[2 * i + 1]
      if (peak[i] >= 500) path += (path ? 'L' : 'M') + x + ' ' + y
      if (peak[i] >= 500 !== peak[next] >= 500) {
        const f = (500 - peak[i]) / (peak[next] - peak[i])
        path += (path ? 'L' : 'M') + (x + f * (nodes[2 * next] - x)) + ' ' + (y + f * (nodes[2 * next + 1] - y))
      }
    }
    if (path) area += path + 'Z'
  }
  return { outline, area }
}
