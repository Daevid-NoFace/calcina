import { SLAB_BAND } from './edges'
import { colorOf, sampleAt, type Mesh } from './field'
import type { Bar } from './reinforcement'

export const initialLayers = {
  damage: true, permanent: true, iso: true, others: true, tracking: true, bars: true, dimensions: true, zones: false,
}
export type Layers = typeof initialLayers

/** Mesh width and height [mm], plus display width [mm] for a 1D slab strip. */
export function fieldSize(outline: Float64Array, slab: boolean, reinforced: boolean) {
  let b = 0, h = 0
  for (let k = 0; k < outline.length; k += 2) {
    b = Math.max(b, outline[k])
    h = Math.max(h, outline[k + 1])
  }
  const bMm = Math.round(b * 1e6) / 1e3
  const hMm = Math.round(h * 1e6) / 1e3
  return { bMm, hMm, wMm: slab ? (reinforced ? 1000 : SLAB_BAND * hMm) : bMm }
}

/** Drawing bounds and field size [px]. Leave space for dimensions, legend and selection. */
export function fitField(width: number, height: number, compact: boolean, wMm: number, hMm: number) {
  const top = compact ? 41 : width < 800 ? 51 : 54
  const bottom = compact ? 47 : width < 800 ? 29 : 32
  const scale = Math.min(Math.max(1, width - (compact ? 166 : 206)) / wMm, Math.max(1, height - top - bottom) / hMm, 600 / hMm)
  const W = Math.max(1, Math.round(scale * wMm)), H = Math.max(1, Math.round(scale * hMm))
  const left = Math.round((width - W) / 2)
  return { W, H, left, top: Math.round((height - H + top - bottom) / 2) }
}

export const bubble = { width: 132, height: 62 }
type Marker = { x: number; y: number }

/** Position the reading in field-local px. A dense layout can fall back to a footer. */
export function placeReading(anchor: Marker, avoid: Marker[], W: number, H: number, margin: number, webRight?: number) {
  const { width, height } = bubble
  const x = Math.max(Math.min(anchor.x - width / 2, Math.max(W - width, 0)), Math.min(0, W - width))
  const y = Math.max(0, Math.min(H - height, anchor.y - height / 2))
  const candidates = [
    { left: x, top: anchor.y - height - 23 },
    { left: x, top: anchor.y + 23 },
    { left: anchor.x + 23, top: y },
    { left: anchor.x - 23 - width, top: y },
  ]
  // Use the void beside the web in a T-section, leaving the hot edges visible.
  if (webRight !== undefined && anchor.x <= webRight) {
    candidates.unshift({ left: Math.max(webRight + 24, anchor.x + 23), top: y })
  }
  return candidates.find(({ left, top }) =>
    left >= -margin && left + width <= W + margin && top >= 0 && top + height <= H &&
    !avoid.some(p => p.x > left - 14 && p.x < left + width + 14 && p.y > top - 14 && p.y < top + height + 14))
}

/** A solver frame [°C], with each bar sampled at its thermal coordinates [mm]. */
export function sampleFrame(r: Mesh & { frames: Float32Array }, minute: number, bars: Bar[]) {
  const n = r.nodes.length / 2
  const frame = r.frames.subarray(minute * n, (minute + 1) * n)
  let lo = Infinity, hi = -Infinity
  for (const v of frame) {
    if (v < lo) lo = v
    if (v > hi) hi = v
  }
  const samples = bars.map(bar => {
    const temp = sampleAt(r, frame, bar.sampleX / 1000, bar.y / 1000)
    const rgb = colorOf(temp ?? 20)
    const color = `rgb(${rgb & 255},${(rgb >> 8) & 255},${(rgb >> 16) & 255})`
    return { bar, temp, color }
  })
  return { frame, samples, lo, hi }
}
export type Sample = ReturnType<typeof sampleFrame>
