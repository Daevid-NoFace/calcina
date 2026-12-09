import { evalAt, locate, type Mesh } from './field'

/**
 * Temperature history [°C] at (x, y) [m]: `minutes + 1` values, one per frame, by T3
 * interpolation. The point is located once and its weights are reused for every
 * frame. `null` when the point is outside the section.
 */
export function series(frames: Float32Array, mesh: Mesh, minutes: number, x: number, y: number): number[] | null {
  const loc = locate(mesh, x, y)
  if (!loc) return null
  const n = mesh.nodes.length / 2
  return Array.from({ length: minutes + 1 }, (_, m) => evalAt(mesh, frames.subarray(m * n, (m + 1) * n), loc))
}

/** ISO 834 gas temperature [°C] at minute `min`: 20 + 345·log10(8·min + 1). */
export const gasIso834 = (min: number) => 20 + 345 * Math.log10(8 * min + 1)
