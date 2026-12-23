import { describe, expect, it } from 'vitest'
import { buildProject, initialState, switchTemplate } from './builder'
import { maxBytes } from './reportBundle'
import { MAX_BYTES, decodeProject, encodeProject, fieldLimit } from './share'

describe('share link', () => {
  it('round-trips projects', async () => {
    for (const j of [buildProject(initialState), buildProject(switchTemplate(initialState, 'i_beam')), '', 'ñ€ {"a":1}']) {
      const s = await encodeProject(j)
      expect(s).toMatch(/^[A-Za-z0-9_-]+$/)
      expect(await decodeProject(s)).toBe(j)
    }
  })

  it('rejects garbage and truncated links', async () => {
    const good = await encodeProject(buildProject(initialState))
    for (const bad of ['', '!!!', 'a', 'AAAA', 'not base64 at all', good.slice(0, good.length - 6), good.slice(0, 3)]) {
      await expect(decodeProject(bad)).rejects.toThrow()
    }
  })

  it('caps decompression at MAX_BYTES', async () => {
    const big = await encodeProject('a'.repeat(MAX_BYTES + 1)).catch(() => null)
    // Encoding is capped by the same pipe only on output; the decode must reject.
    expect(big).not.toBeNull()
    await expect(decodeProject(big as string)).rejects.toThrow()
    const edge = 'x'.repeat(MAX_BYTES)
    expect(await decodeProject(await encodeProject(edge))).toBe(edge)
    await expect(decodeProject('A'.repeat(2 * MAX_BYTES + 1))).rejects.toThrow()
  })
})

describe('anchorage fields limit', () => {
  it('follows the section and duration within its bounds', () => {
    expect(fieldLimit(0, 60)).toBe(MAX_BYTES)
    expect(fieldLimit(1581, 60)).toBe(1581 * 61 * 2 * 64)
    expect(fieldLimit(1_000_000, 240)).toBe(maxBytes)
    expect(fieldLimit(1581, NaN)).toBe(MAX_BYTES)
  })
})
