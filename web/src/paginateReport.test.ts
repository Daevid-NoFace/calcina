import { expect, it } from 'vitest'
import { fittingPrefix } from './paginateReport'

it('packs the longest prefix without losing or repeating rows', () => {
  for (const length of [0, 1, 2, 31, 32, 33, 5000]) {
    for (const capacity of [0, 1, 16, 27, 32, 99, 5000]) {
      const size = fittingPrefix(length, (n) => n <= capacity)
      expect(size).toBe(Math.min(length, capacity))
    }
  }
})
