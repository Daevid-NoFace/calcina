import { expect, it } from 'vitest'
import { readReport } from './report'
import { toggleAnnex, toggleMethod } from './reportLabels'

it('restores worked calculations after the last method is unchecked', () => {
  const report = readReport({ annexes: ['B','F'], methods: ['zones'], minute: 105 }, 120, 'en')
  const cleared = toggleMethod(report, 'zones')
  expect(cleared).toMatchObject({ annexes: ['B'], methods: [] })
  expect(toggleAnnex(cleared, 'F')).toMatchObject({
    annexes: ['B','F'], methods: ['isotherm500', 'zones', 'shear'], minute: 105, language: 'en',
  })
})

it('remembers the selected methods when hiding and showing annex F', () => {
  const report = readReport({ annexes: ['A', 'F'], methods: ['shear'], directions: 'both' }, 120, 'es')
  const hidden = toggleAnnex(report, 'F')
  expect(hidden.annexes).toEqual(['A'])
  expect(toggleAnnex(hidden, 'F')).toEqual(report)
  expect(report.methods).toEqual(['shear'])
})
