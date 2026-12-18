import { expect, it } from 'vitest'
import { fitCover, fittingPrefix } from './paginateReport'

it('keeps the original identification when the complete summary fits', () => {
  const text = 'Project '.repeat(30)
  const project = { textContent: text, dataset: { coverField: 'Project' } }
  expect(fitCover([project], () => true)).toEqual([])
  expect(project.textContent).toBe(text)
})

it('reserves space for checks and warnings and carries every shortened field forward in full', () => {
  const fields = [
    { textContent: 'B-01', dataset: { coverField: 'Element' } },
    { textContent: 'Site 🔥 North', dataset: { coverField: 'Project' } },
    { textContent: 'Calcina team', dataset: { coverField: 'Author' } },
  ]
  const fits = () => fields.every(({ textContent }) => Array.from(textContent).length <= 7)
  expect(fitCover(fields, fits)).toEqual([
    { label: 'Project', text: 'Site 🔥 North' },
    { label: 'Author', text: 'Calcina team' },
  ])
  expect(fields.map((f) => f.textContent)).toEqual(['B-01', 'Site 🔥…', 'Calcin…'])
  expect(fits()).toBe(true)
})

it('packs the longest prefix without losing or repeating rows', () => {
  for (const length of [0, 1, 2, 31, 32, 33, 5000]) {
    for (const capacity of [0, 1, 16, 27, 32, 99, 5000]) {
      const size = fittingPrefix(length, (n) => n <= capacity)
      expect(size).toBe(Math.min(length, capacity))
    }
  }
})
