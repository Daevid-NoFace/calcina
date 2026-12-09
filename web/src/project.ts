import type { SolverInput } from './types'

/**
 * Project JSON (version 1) of a rectangle with per-face exposure. The rectangle
 * template's edge order is bottom, right, top, left.
 */
export function rectProject({ b, h, faces, duration }: SolverInput): string {
  const exp = (on: boolean) => (on ? 'fire' : 'ambient')
  return JSON.stringify({
    version: 1,
    section: { rect: { b, h } },
    exposure: [faces.bottom, faces.right, faces.top, faces.left].map(exp),
    fire: 'iso834',
    duration_min: duration,
  })
}
