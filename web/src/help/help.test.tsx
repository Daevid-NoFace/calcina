import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { DocumentLanguage } from '../i18n'
import { en as appEn } from '../i18n/en'
import { es as appEs } from '../i18n/es'
import { en } from './en'
import { es } from './es'
import HelpWindow from './HelpWindow'
import { BOOKS, LINKS, topicFor, type Block, type TopicId } from './structure'

const manuals = { es: es(appEs), en: en(appEn) }
const ids: TopicId[] = Object.values(BOOKS).flat()

/** Every string of a value. The corner cell of a table is the one text left empty. */
function strings(value: unknown): unknown[] {
  if (Array.isArray(value)) return value.flatMap(strings)
  if (value && typeof value === 'object') {
    if ('table' in value) {
      const [[, ...head], ...rows] = (value as { table: string[][] }).table
      return strings([head, rows, (value as { label?: string }).label])
    }
    return Object.values(value).flatMap(strings)
  }
  return [value]
}

/** Block kinds with their sizes, which both languages must share. */
function shape(block: Block) {
  if (typeof block === 'string') return 'p'
  if ('table' in block) return 'table ' + block.table.map(row => row.length)
  if ('figure' in block) return `${block.figure} ${block.key.length}`
  const [kind, value] = Object.entries(block)[0]
  return Array.isArray(value) ? `${kind} ${value.length}` : kind
}

it.each(Object.entries(manuals))('has complete texts in %s', (_, manual) => {
  for (const id of ids) {
    expect(manual.topics[id].title).toBeTruthy()
    expect(manual.topics[id].body.length).toBeGreaterThan(0)
    expect(manual.index[id].length).toBeGreaterThan(0)
  }
  for (const text of strings(manual)) {
    expect(typeof text).toBe('string')
    expect(text).not.toBe('')
    expect(text).not.toContain('undefined')
    expect((text as string).split('**').length % 2).toBe(1)
  }
})

it('has the same structure in both languages', () => {
  for (const id of ids) expect(manuals.en.topics[id].body.map(shape), id).toEqual(manuals.es.topics[id].body.map(shape))
})

it('links each topic to other topics once', () => {
  for (const id of ids) {
    expect(LINKS[id].see).not.toContain(id)
    expect(new Set(LINKS[id].see).size).toBe(LINKS[id].see.length)
  }
})

it('opens the topic of the current screen', () => {
  expect(topicFor('model', 'section')).toBe('section')
  expect(topicFor('model', 'reinforcement')).toBe('reinforcement')
  expect(topicFor('model', 'materials')).toBe('reinforcement')
  expect(topicFor('model', 'actions')).toBe('actions')
  expect(topicFor('thermal', 'section')).toBe('map')
  expect(topicFor('resistance', 'section')).toBe('failure')
  expect(topicFor('comparison', 'section')).toBe('compare')
  expect(topicFor('report', 'section')).toBe('report')
})

it.each(['es', 'en'] as const)('renders the window in %s', lang => {
  const html = renderToStaticMarkup(<DocumentLanguage lang={lang}>
    <HelpWindow at={{ area: 'resistance', tab: 'section' }} compact={false} onClose={() => {}} />
  </DocumentLanguage>)
  const manual = manuals[lang]
  expect(html).toContain(manual.ui.title)
  expect(html).toContain(manual.topics.failure.title)
  expect(html).toContain('aria-current="page"')
  expect(html).toContain('scope="row"')
  expect(html).not.toContain('**')
})

it('quotes the ISO 834 gas temperatures of the code', () => {
  for (const manual of Object.values(manuals)) {
    const block = manual.topics.fireCurves.body.find(b => typeof b === 'object' && 'table' in b) as { table: string[][] }
    for (const [minute, iso] of block.table.slice(1)) {
      expect(parseInt(iso, 10)).toBe(Math.round(20 + 345 * Math.log10(8 * Number(minute) + 1)))
    }
  }
})
