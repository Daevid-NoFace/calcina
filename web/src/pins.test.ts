import { describe, expect, it } from 'vitest'
import { addPin, dropOutside, removePin, type Pin } from './pins'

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
    expect(dropOutside(p, 25, 100).map((r) => r.x)).toEqual([10, 20])
    expect(dropOutside(p, 100, 20).map((r) => r.y)).toEqual([10, 20])
    expect(dropOutside(p, 30, 30)).toHaveLength(3)
  })
})
