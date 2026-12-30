//! User manual in a window over the app: contents tree, index and short topics. Loaded on demand.

import { useEffect, useId, useLayoutEffect, useRef, useState, type PointerEvent, type ReactNode } from 'react'
import { useLang, useT } from '../i18n'
import { Icon } from '../Icon'
import { useWorkspace, type Area, type ModelTab } from '../workspaceContext'
import { en } from './en'
import { es } from './es'
import { BOOKS, LINKS, topicFor, type Block, type BookId, type HelpText, type TopicId } from './structure'
import './help.css'

/** Space kept between the movable window and the viewport edges [px]. */
const MARGIN = 12

const books = Object.keys(BOOKS) as BookId[]
const bookOf = (id: TopicId) => books.find(book => (BOOKS[book] as readonly TopicId[]).includes(id))!
const plain = (text: string) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()

/** Text with `**control name**` marks, rendered as plain elements (no HTML injection). */
const rich = (text: string): ReactNode => text.split('**').map((part, i) => i % 2 ? <strong key={i}>{part}</strong> : part)

function Isotherm({ alt, names }: { alt: string; names: string[] }) {
  return <figure className="help-isotherm">
    <svg role="img" aria-label={alt} width="150" height="196" viewBox="0 0 150 196">
      <path fill="#f4b183" d="M9 8H141V186H9Z" />
      <path fill="#dfe6f7" d="M24 8H126V134Q126 174 86 174H64Q24 174 24 134Z" />
      <path fill="none" stroke="#202124" strokeWidth="2" strokeDasharray="6 4" d="M24 8V134Q24 174 64 174H86Q126 174 126 134V8" />
      <path fill="none" stroke="#c2410c" strokeWidth="4" d="M9 8V186H141V8" />
      <path stroke="#64748b" strokeWidth="4" d="M7 8H143" />
      <g fill="#0066cc" stroke="#fff" strokeWidth="1.5">
        <circle cx="27" cy="165" r="6" /><circle cx="75" cy="165" r="6" /><circle cx="123" cy="165" r="6" />
      </g>
    </svg>
    <figcaption>
      {['hot', 'cold', 'line', 'bar', 'caption'].map((kind, i) => <span key={kind} className={'help-key-' + kind}>{names[i]}</span>)}
    </figcaption>
  </figure>
}

function Axis({ alt, cover }: { alt: string; cover: string }) {
  return <figure>
    <svg role="img" aria-label={alt} width="300" height="128" viewBox="0 0 300 128">
      <path fill="#dfe6f7" d="M10 4H290V110H10Z" />
      <path stroke="#c2410c" strokeWidth="4" d="M10 110H290" />
      <path stroke="#64748b" strokeWidth="6" d="M10 78H290" />
      <circle cx="150" cy="58" r="17" fill="#0066cc" />
      <path stroke="#202124" strokeWidth="1.3" fill="none" d="M150 58H226M220 58V108M215 58h10M215 108h10M64 81V108M59 81h10M59 108h10" />
      <g fontSize="14" fill="#202124">
        <text x="230" y="72" fontWeight="600">a</text>
        <text x="74" y="101">{cover}</text>
      </g>
    </svg>
  </figure>
}

function Content({ block, note }: { block: Block; note: string }) {
  if (typeof block === 'string') return <p>{rich(block)}</p>
  if ('h' in block) return <h2>{rich(block.h)}</h2>
  if ('steps' in block) return <ol>{block.steps.map((item, i) => <li key={i}>{rich(item)}</li>)}</ol>
  if ('list' in block) return <ul>{block.list.map((item, i) => <li key={i}>{rich(item)}</li>)}</ul>
  if ('note' in block) return <p className="help-note"><strong>{note}</strong> {rich(block.note)}</p>
  if ('figure' in block) return block.figure === 'isotherm'
    ? <Isotherm alt={block.alt} names={block.key} />
    : <Axis alt={block.alt} cover={block.key[0]} />
  const [head, ...rows] = block.table
  return <table aria-label={block.label}>
    <thead><tr>{head.map((cell, i) => cell ? <th key={i} scope="col">{rich(cell)}</th> : <td key={i} />)}</tr></thead>
    <tbody>{rows.map((row, i) => <tr key={i}>{row.map((cell, j) => j
      ? <td key={j}>{rich(cell)}</td>
      : <th key={j} scope="row">{rich(cell)}</th>)}</tr>)}</tbody>
  </table>
}

function Topic({ text, id }: { text: HelpText; id: TopicId }) {
  return text.topics[id].body.map((block, i) => <Content key={id + i} block={block} note={text.ui.note} />)
}

export default function HelpWindow({ at, compact, onClose }: {
  /** Screen the reader was on when asking for help; it picks the first topic. */
  at: { area: Area; tab: ModelTab }
  compact: boolean
  onClose: () => void
}) {
  const t = useT()
  const { lang } = useLang()
  const { navigate, setModelTab } = useWorkspace()
  const text = (lang === 'es' ? es : en)(t)
  const { ui } = text
  const [view, setView] = useState<{ topic: TopicId; past: TopicId[] }>(() => ({ topic: topicFor(at.area, at.tab), past: [] }))
  /** Wide: the contents pane is shown. Compact: it replaces the topic. */
  const [nav, setNav] = useState(!compact)
  const [tab, setTab] = useState<'contents' | 'index'>('contents')
  const [open, setOpen] = useState(() => new Set([bookOf(view.topic)]))
  const [query, setQuery] = useState('')
  /** Position of the wide window: distances from the right and top edges of the viewport [px]. */
  const [position, setPosition] = useState({ right: 312, top: 96 })
  const dialog = useRef<HTMLDialogElement>(null)
  const article = useRef<HTMLElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const drag = useRef<{ x: number; y: number; right: number; top: number }>(null)
  const field = useId()

  function clamp({ right, top }: { right: number; top: number }) {
    const el = dialog.current!
    return {
      right: Math.max(MARGIN, Math.min(right, innerWidth - el.offsetWidth - MARGIN)),
      top: Math.max(MARGIN, Math.min(top, innerHeight - el.offsetHeight - MARGIN)),
    }
  }
  useLayoutEffect(() => {
    const el = dialog.current!
    if (compact) el.showModal()
    else el.show()
    return () => el.close()
  }, [compact])
  // The clamped position is stored, so that hiding the pane keeps the right edge where it is.
  useLayoutEffect(() => {
    if (compact) return
    const fit = () => setPosition(clamp)
    fit()
    addEventListener('resize', fit)
    return () => removeEventListener('resize', fit)
  }, [compact, nav])
  useEffect(() => {
    article.current!.scrollTop = 0
    heading.current!.focus({ preventScroll: true })
  }, [view])
  useEffect(() => () => { delete document.documentElement.dataset.helpPrint }, [])

  function show(topic: TopicId, past: TopicId[]) {
    setView({ topic, past })
    setOpen(books => new Set(books).add(bookOf(topic)))
    if (compact) setNav(false)
  }
  const visit = (topic: TopicId) => show(topic, topic === view.topic ? view.past : [...view.past, view.topic])

  function print() {
    const root = document.documentElement
    root.dataset.helpPrint = ''
    // Where `afterprint` never fires, the next interaction clears the mark before a report can be printed.
    // Not right after `print()`: on iOS it returns before printing.
    const events = ['afterprint', 'pointerdown', 'keydown']
    const done = () => {
      delete root.dataset.helpPrint
      events.forEach(event => removeEventListener(event, done, true))
    }
    events.forEach(event => addEventListener(event, done, true))
    window.print()
  }

  const { go, see } = LINKS[view.topic]
  const target = go && (go.tab === 'fire' ? t.fireCurve : go.tab === 'section' ? t.section : t.editor[go.tab ?? go.area])
  function goThere() {
    if (go!.tab) setModelTab(go!.tab)
    navigate(go!.area)
    if (compact) onClose()
    else setNav(false)
  }

  function grab(e: PointerEvent<HTMLDivElement>) {
    if (compact || e.button !== 0 || (e.target as Element).closest('button')) return
    e.currentTarget.setPointerCapture(e.pointerId)
    drag.current = { x: e.clientX, y: e.clientY, ...position }
  }
  function move(e: PointerEvent) {
    const from = drag.current
    if (from) setPosition(clamp({ right: from.right - (e.clientX - from.x), top: from.top + (e.clientY - from.y) }))
  }

  const entries = books.flatMap(book => [...BOOKS[book]])
    .flatMap(id => text.index[id].map(word => ({ word, id })))
    .sort((a, b) => a.word.localeCompare(b.word, lang))
  const found = entries.filter(entry => plain(entry.word).includes(plain(query.trim())))
  const title = text.topics[view.topic].title

  return <>
    <dialog ref={dialog} className={'help-window' + (compact ? ' compact' : '') + (nav ? ' nav' : '')} aria-label={ui.title}
      style={compact ? undefined : position}
      onCancel={e => { e.preventDefault(); onClose() }}
      onKeyDown={e => {
        if (e.key !== 'Escape') return
        e.preventDefault()
        onClose()
      }}>
      <div className="help-titlebar" onPointerDown={grab} onPointerMove={move}
        onLostPointerCapture={() => { drag.current = null }}>
        <img src={import.meta.env.BASE_URL + 'favicon.svg'} alt="" width="18" height="18" draggable={false} />
        <strong>{ui.title}</strong>
        <button type="button" aria-label={ui.close} title={ui.close} onClick={onClose}><Icon name="close" size={16} /></button>
      </div>
      <div className="help-toolbar">
        <button type="button" onClick={() => setNav(!nav)}>
          <Icon name="sidebar" />{compact ? (nav ? ui.topic : ui.contents) : (nav ? ui.hide : ui.show)}
        </button>
        <button type="button" disabled={!view.past.length} onClick={() => show(view.past.at(-1)!, view.past.slice(0, -1))}>
          <Icon name="back" />{ui.back}
        </button>
        <button type="button" onClick={print}><Icon name="print" />{ui.print}</button>
      </div>
      <div className="help-body">
        {nav && <div className="help-nav">
          <div className="help-tabs">
            {(['contents', 'index'] as const).map(key =>
              <button key={key} type="button" aria-pressed={tab === key} onClick={() => setTab(key)}>{ui[key]}</button>)}
          </div>
          {tab === 'contents' ? <div className="help-list">
            {books.map(book => <div key={book}>
              <button type="button" className="help-book" aria-expanded={open.has(book)} onClick={() => {
                const next = new Set(open)
                if (!next.delete(book)) next.add(book)
                setOpen(next)
              }}><Icon name={open.has(book) ? 'bookOpen' : 'book'} />{text.books[book]}</button>
              {open.has(book) && BOOKS[book].map(id =>
                <button key={id} type="button" className="help-leaf" aria-current={id === view.topic ? 'page' : undefined}
                  onClick={() => visit(id)}><Icon name="topic" size={16} />{text.topics[id].title}</button>)}
            </div>)}
          </div> : <>
            <div className="help-find">
              <label htmlFor={field}>{ui.find}</label>
              <input id={field} className="lab-field" type="text" value={query} onChange={e => setQuery(e.target.value)} />
            </div>
            <div className="help-list">
              {found.map(entry => <button key={entry.id + entry.word} type="button" onClick={() => visit(entry.id)}>{entry.word}</button>)}
              <p role="status">{found.length ? '' : ui.none}</p>
            </div>
          </>}
        </div>}
        <article ref={article} className="help-topic">
          <h1 ref={heading} tabIndex={-1}>{title}</h1>
          <Topic text={text} id={view.topic} />
          {go && <button type="button" className="lab-button" onClick={goThere}><Icon name="goto" size={15} />{ui.go + ' ' + target}</button>}
          <div className="help-see">
            <h2>{ui.see}</h2>
            {see.map(id => <button key={id} type="button" onClick={() => visit(id)}>{text.topics[id].title}</button>)}
          </div>
        </article>
      </div>
    </dialog>
    {/* What the Print button puts on paper: outside the dialog, so that pages break normally. */}
    <div className="help-topic help-print">
      <h1>{title}</h1>
      <Topic text={text} id={view.topic} />
    </div>
  </>
}
