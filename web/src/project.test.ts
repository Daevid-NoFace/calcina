import { describe, expect, it } from 'vitest'
import { rectProject } from './project'

describe('rectProject', () => {
  it('is a version-1 rect project with exposure in bottom, right, top, left order', () => {
    const p = JSON.parse(
      rectProject({ b: 300, h: 500, faces: { bottom: true, top: false, left: true, right: false }, duration: 90 }),
    )
    expect(p).toEqual({
      version: 1,
      section: { rect: { b: 300, h: 500 } },
      exposure: ['fire', 'ambient', 'ambient', 'fire'],
      fire: 'iso834',
      duration_min: 90,
    })
  })
})
