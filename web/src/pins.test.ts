import { describe, expect, it } from 'vitest'
import tee from './fixtures/core_tee_60.json'
import { rectMesh } from './fixtures/mesh'
import { addPin, dropOutside, removePin, stepCursor, type Pin } from './pins'

const three = () => [[10, 10], [20, 20], [30, 30]].reduce<Pin[]>((p, [x, y]) => addPin(p, x, y), [])

describe('pins', () => {
  it('adds up to 3 with distinct colours and numbers', () => {
    const p = three()
    expect(p).toHaveLength(3)
    expect(new Set(p.map((q) => q.color)).size).toBe(3)
    expect(p.map((q) => q.num)).toEqual([1, 2, 3])
  })

  it('a 4th pin replaces the oldest and reuses its colour', () => {
    const p = three()
    const q = addPin(p, 40, 40)
    expect(q).toHaveLength(3)
    expect(q.map((r) => [r.x, r.y])).toEqual([[20, 20], [30, 30], [40, 40]])
    expect(q[2].color).toBe(p[0].color)
    expect(q[2].num).toBe(4)
    expect(new Set(q.map((r) => r.id)).size).toBe(3)
  })

  it('removes by id and frees the colour', () => {
    const p = three()
    const q = removePin(p, p[1].id)
    expect(q.map((r) => r.id)).toEqual([p[0].id, p[2].id])
    expect(addPin(q, 5, 5).at(-1)?.color).toBe(p[1].color)
  })

  it('drops pins outside a new section, keeping the borders', () => {
    const p = three()
    const sec = (b: number, h: number) => rectMesh(4, 4, b / 1000, h / 1000)
    expect(dropOutside(p, sec(25, 100)).map((r) => r.x)).toEqual([10, 20])
    expect(dropOutside(p, sec(100, 20)).map((r) => r.y)).toEqual([10, 20])
    expect(dropOutside(p, sec(30, 30))).toHaveLength(3)
  })

  it('drops pins in the void of a T', () => {
    const mesh = { nodes: tee.nodes, triangles: tee.triangles }
    const p = addPin(addPin([], 240, 100), 50, 100) // web, void under the flange
    expect(dropOutside(p, mesh).map((r) => [r.x, r.y])).toEqual([[240, 100]])
  })
})

describe('stepCursor', () => {
  const near = (a: number, b: number) => Math.abs(a - b) < 1e-9
  it('steps by 1% of the box, x10 with shift', () => {
    const r = stepCursor({ x: 100, y: 200 }, 'ArrowRight', false, 300, 600)!
    expect(near(r.x, 103) && near(r.y, 200)).toBe(true)
    const s = stepCursor({ x: 100, y: 200 }, 'ArrowLeft', true, 300, 600)!
    expect(near(s.x, 70)).toBe(true)
  })
  it('Up increases y, Down decreases it', () => {
    expect(near(stepCursor({ x: 0, y: 200 }, 'ArrowUp', false, 300, 600)!.y, 206)).toBe(true)
    expect(near(stepCursor({ x: 0, y: 200 }, 'ArrowDown', false, 300, 600)!.y, 194)).toBe(true)
  })
  it('clamps to the box', () => {
    const hi = stepCursor({ x: 299, y: 599 }, 'ArrowUp', true, 300, 600)!
    expect(hi.y).toBe(600)
    expect(stepCursor({ x: 299, y: 599 }, 'ArrowRight', true, 300, 600)!.x).toBe(300)
    expect(stepCursor({ x: 1, y: 1 }, 'ArrowLeft', true, 300, 600)!.x).toBe(0)
    expect(stepCursor({ x: 1, y: 1 }, 'ArrowDown', true, 300, 600)!.y).toBe(0)
  })
  it('returns null for other keys', () => {
    expect(stepCursor({ x: 1, y: 1 }, 'a', false, 300, 600)).toBeNull()
  })
})
