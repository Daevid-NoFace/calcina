/**
 * Shape of the user manual, shared by both languages: books, topic order, links and the topic that
 * each screen opens. The texts live in `es.ts` and `en.ts`.
 */
import type { useT } from '../i18n'
import type { Area, ModelTab } from '../workspaceContext'

/** Interface dictionary, so the manual names buttons exactly as the app does. */
export type Dict = ReturnType<typeof useT>

export const BOOKS = {
  start: ['about', 'firstBeam', 'screen'],
  model: ['section', 'fire', 'reinforcement', 'actions'],
  thermal: ['map', 'points', 'minute'],
  resistance: ['curves', 'failure', 'compare'],
  files: ['report', 'save', 'link'],
  concepts: ['fireCurves', 'isotherm', 'zones', 'shear', 'frp', 'rating'],
  problems: ['limits', 'errors'],
} as const

export type BookId = keyof typeof BOOKS
export type TopicId = (typeof BOOKS)[BookId][number]

/** A plain string is a paragraph. `**text**` inside any string marks the name of a control. */
export type Block =
  | string
  | { h: string }
  | { steps: string[] }
  | { list: string[] }
  | { note: string }
  /** First row: column headers. First column: row headers. */
  | { table: string[][]; label: string }
  | { figure: 'isotherm' | 'axis'; alt: string; key: string[] }

export type HelpText = {
  ui: {
    title: string; close: string; contents: string; index: string; hide: string; show: string; topic: string
    back: string; print: string; find: string; none: string; note: string; see: string
    /** Prefix of the button that opens a screen, followed by the name of the screen. */
    go: string
  }
  books: Record<BookId, string>
  topics: Record<TopicId, { title: string; body: Block[] }>
  /** Index entries of each topic. */
  index: Record<TopicId, string[]>
}

type Links = { go?: { area: Area; tab?: ModelTab }; see: TopicId[] }

/** Screen a topic can open and related topics. Opening a screen never changes the project. */
export const LINKS: Record<TopicId, Links> = {
  about: { see: ['firstBeam', 'screen', 'limits'] },
  firstBeam: { go: { area: 'model', tab: 'section' }, see: ['fire', 'reinforcement', 'failure'] },
  screen: { see: ['firstBeam', 'minute', 'save'] },
  section: { go: { area: 'model', tab: 'section' }, see: ['fire', 'reinforcement', 'errors'] },
  fire: { go: { area: 'model', tab: 'section' }, see: ['fireCurves', 'section', 'map'] },
  reinforcement: { go: { area: 'model', tab: 'reinforcement' }, see: ['actions', 'points', 'frp'] },
  actions: { go: { area: 'model', tab: 'actions' }, see: ['failure', 'curves', 'reinforcement'] },
  map: { go: { area: 'thermal' }, see: ['points', 'minute', 'isotherm'] },
  points: { go: { area: 'thermal' }, see: ['map', 'minute', 'reinforcement'] },
  minute: { see: ['map', 'curves', 'report'] },
  curves: { go: { area: 'resistance' }, see: ['failure', 'isotherm', 'shear'] },
  failure: { go: { area: 'resistance' }, see: ['rating', 'shear', 'actions'] },
  compare: { go: { area: 'comparison' }, see: ['failure', 'frp', 'save'] },
  report: { go: { area: 'report' }, see: ['save', 'link', 'minute'] },
  save: { see: ['link', 'report', 'errors'] },
  link: { see: ['save', 'report'] },
  fireCurves: { go: { area: 'model', tab: 'fire' }, see: ['fire', 'rating', 'limits'] },
  isotherm: { go: { area: 'resistance' }, see: ['zones', 'rating', 'failure'] },
  zones: { go: { area: 'resistance' }, see: ['isotherm', 'curves', 'limits'] },
  shear: { go: { area: 'resistance' }, see: ['failure', 'rating', 'reinforcement'] },
  frp: { go: { area: 'model', tab: 'reinforcement' }, see: ['compare', 'reinforcement', 'limits'] },
  rating: { go: { area: 'resistance' }, see: ['failure', 'isotherm', 'fireCurves'] },
  limits: { see: ['about', 'errors', 'rating'] },
  errors: { see: ['limits', 'section', 'reinforcement'] },
}

/** Topic for the screen the reader is looking at. Materials has no topic of its own. */
export function topicFor(area: Area, tab: ModelTab): TopicId {
  if (area === 'model') return tab === 'fire' ? 'fireCurves' : tab === 'section' ? 'section' : tab === 'actions' ? 'actions' : 'reinforcement'
  return { thermal: 'map', resistance: 'failure', comparison: 'compare', report: 'report' }[area] as TopicId
}
