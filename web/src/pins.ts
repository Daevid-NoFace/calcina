import type { Bar } from './reinforcement'
import { locate, type Mesh } from './field'

/** A point of the section whose temperature history is plotted. Position in mm. */
export interface Pin {
  pending?: never
  bar?: Bar
  /** Unique among the current pins. */
  id: number
  /** Position from the left face [mm]. */
  x: number
  /** Position from the bottom face [mm]. */
  y: number
  /** 0..MAX_PINS-1: palette slot, stable for the pin's life. */
  color: number
  /** 1-based label number, stable for the pin's life. */
  num: number
}

/** A reopened bar reference waiting for a valid mechanical layout. */
export type TrackedPin = Pin | (Pick<Pin, 'id' | 'num' | 'color'> & {
  pending: Pick<Bar, 'key' | 'row'>
  bar?: never
})

export const MAX_PINS = 6

/**
 * Adds a pin at (x, y) [mm]. With six pins already, the oldest is replaced. The new
 * pin takes the free colour slot (the one the replaced/absent pins do not use) and
 * the next number after the largest in use.
 */
export function addPin(pins: Pin[], x: number, y: number, bar?: Bar): Pin[]
export function addPin(pins: TrackedPin[], x: number, y: number, bar?: Bar): TrackedPin[]
export function addPin(pins: TrackedPin[], x: number, y: number, bar?: Bar): TrackedPin[] {
  if (bar && pins.some(p => p.bar?.key === bar.key)) return pins
  const kept = pins.length >= MAX_PINS ? pins.slice(1) : pins
  const color = PIN_COLORS.findIndex((_, c) => !kept.some((p) => p.color === c))
  const id = pins.reduce((m, p) => Math.max(m, p.id), 0) + 1
  const num = pins.reduce((m, p) => Math.max(m, p.num), 0) + 1
  return [...kept, { id, x, y, color, num, bar }]
}

/** Removes the pin with this id. */
export const removePin = <T extends TrackedPin>(pins: T[], id: number): T[] => pins.filter((p) => p.id !== id)

/** Keeps the pins located on the mesh (borders are inside); the others are dropped. */
export const dropOutside = (pins: Pin[], mesh: Mesh): Pin[] =>
  pins.filter((p) => locate(mesh, p.x / 1000, p.y / 1000) !== null)

/** Marker/line colours by `Pin.color` slot (white-outlined on the map, plain on the chart). */
export const PIN_COLORS = ['#1d4ed8', '#15803d', '#7e22ce', '#b45309', '#be185d', '#0e7490']

/** Fills `{n}`, `{x}`, `{y}` of an i18n template; x and y are rounded to whole mm. */
export const pinLabel = (tpl: string, p: Pin): string =>
  tpl.replace('{n}', String(p.num)).replace('{x}', String(Math.round(p.x))).replace('{y}', String(Math.round(p.y)))

const STEP = new Map<string, [number, number]>([
  ['ArrowRight', [1, 0]],
  ['ArrowLeft', [-1, 0]],
  ['ArrowUp', [0, 1]],
  ['ArrowDown', [0, -1]],
])

/**
 * Moves the keyboard cursor [mm] one step for an arrow key: bMm/100 in x or hMm/100 in y
 * (x10 with shift), clamped to the section box. Up increases y (measured from the bottom).
 * Returns null for any other key.
 */
export function stepCursor(
  cur: { x: number; y: number },
  key: string,
  shift: boolean,
  bMm: number,
  hMm: number,
): { x: number; y: number } | null {
  const k = shift ? 10 : 1
  const d = STEP.get(key)
  if (!d) return null
  const [dx, dy] = d
  return {
    x: Math.min(bMm, Math.max(0, cur.x + (dx * k * bMm) / 100)),
    y: Math.min(hMm, Math.max(0, cur.y + (dy * k * hMm) / 100)),
  }
}

/** Manual pins remain fixed. A missing relative bar position ends its history. */
export function followBars(pins: TrackedPin[], bars: Bar[]): Pin[] {
  return pins.flatMap(pin => {
    if (!pin.pending && !pin.bar) return [pin]
    const key = pin.pending?.key ?? pin.bar?.key
    const bar = bars.find(b => b.key === key)
    if (bar && bar === pin.bar) return [pin]
    const { id, num, color } = pin
    return bar ? [{ id, num, color, bar, x: bar.sampleX, y: bar.y }] : []
  })
}
