import { sampleT3 } from './field'

/**
 * Temperature history [°C] at (x, y) [same unit as b, h]: `minutes + 1` values,
 * one per frame, by T3 interpolation of each frame.
 */
export function series(
  frames: Float32Array,
  nx: number,
  ny: number,
  b: number,
  h: number,
  minutes: number,
  x: number,
  y: number,
): number[] {
  const n = (nx + 1) * (ny + 1)
  return Array.from({ length: minutes + 1 }, (_, m) =>
    sampleT3(frames.subarray(m * n, (m + 1) * n), nx, ny, b, h, x, y),
  )
}

/** ISO 834 gas temperature [°C] at minute `min`: 20 + 345·log10(8·min + 1). */
export const gasIso834 = (min: number) => 20 + 345 * Math.log10(8 * min + 1)
