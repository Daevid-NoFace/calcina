import { fireName } from './projectV3'
import { useId, useRef, useState, type FormEvent } from 'react'
import { locate } from './field'
import { Icon } from './Icon'
import { useT } from './i18n'
import { MAX_PINS, PIN_COLORS, type TrackedPin } from './pins'
import type { SolverResult } from './types'
import { useThermalText } from './thermalText'
import { Inspector, useWorkspace } from './Workspace'

export type Reading = { name: string; short: string; temperature: string; details: string; color: string }

type Props = {
  r: SolverResult | null
  slab: boolean
  minute: number
  depth: string
  hi?: number
  lo?: number
  reading?: Reading
  tracked: TrackedPin[]
  selected?: number
  temperatures: Map<number, string>
  select: (p: TrackedPin) => void
  remove: (id: number) => void
  add: (x: number, y: number) => void
  summary: boolean
}

function PinForm({ r, slab, add, first }: Pick<Props, 'r' | 'slab' | 'add'> & {
  first: React.RefObject<HTMLInputElement | null>
}) {
  const t = useT()
  const s = useThermalText()
  const id = useId()
  const [x, setX] = useState('')
  const [y, setY] = useState('')
  const [error, setError] = useState<'missing' | 'outside' | null>(null)
  function submit(e: FormEvent) {
    e.preventDefault()
    if (!r) return
    const nx = slab ? 5 : Number(x.replace(',', '.'))
    const ny = Number(y.replace(',', '.'))
    if ((!slab && !x.trim()) || !y.trim() || !Number.isFinite(nx + ny)) return setError('missing')
    if (!locate(r, nx / 1000, ny / 1000)) return setError('outside')
    setError(null)
    add(nx, ny)
  }
  const field = (axis: string, value: string, set: (v: string) => void) => (
    <label key={axis}>{axis}
      <input className="lab-field" ref={axis === 'X' || slab ? first : undefined} value={value}
        disabled={!r} inputMode="decimal" aria-invalid={!!error} aria-describedby={error ? id : undefined}
        onChange={e => { set(e.target.value); setError(null) }} />
      <span>mm</span>
    </label>
  )
  const tee = r && 'tee' in JSON.parse(r.input).section
  return <form className="thermal-form" onSubmit={submit}>
    <h3>{s.coordinates}</h3>
    <div>{!slab && field('X', x, setX)}{field('Y', y, setY)}</div>
    {error && <p role="alert" id={id}>{error === 'missing' ? s.missing : tee ? s.outside : t.pinOutside}</p>}
    <button type="submit" className="lab-button" disabled={!r}><Icon name="plus" size={16} />{t.pinAdd}</button>
  </form>
}

function Tracking({ tracked, temperatures, select, remove, selected }: Pick<Props,
  'tracked' | 'temperatures' | 'select' | 'remove' | 'selected'>) {
  const s = useThermalText()
  return <section className="thermal-tracking">
    <h3>{s.tracking}<span>{tracked.length} / {MAX_PINS}</span></h3>
    {tracked.length === 0 && <p>{s.choose}</p>}
    <ul>{tracked.map(p => {
      const color = PIN_COLORS[p.color]
      const name = s.pinName(p)
      const temp = temperatures.get(p.id)
      return <li key={p.id} className={p.id === selected ? 'is-selected' : undefined}>
        <button disabled={!temp} aria-pressed={p.id === selected} onClick={() => select(p)}>
          {p.bar || p.pending
            ? <i style={{ borderColor: color }} />
            : <b style={{ background: color }}>{p.num}</b>}
          {name}
          <span>{temp || s.pending}</span>
        </button>
        <button aria-label={s.remove + ' ' + name} onClick={e => {
          const row = e.currentTarget.closest('li')
          const next = row?.nextElementSibling || row?.previousElementSibling
          const fallback = row?.closest('.thermal-inspector')?.querySelector('input')
          remove(p.id)
          const target = next?.querySelector<HTMLButtonElement>('button:last-child') ?? fallback
          target?.focus()
        }}><Icon name="close" size={16} /></button>
      </li>
    })}</ul>
    <p>{tracked.length < MAX_PINS ? s.rule : s.replace + ' ' + s.pinName(tracked[0]) + '.'}</p>
  </section>
}

export function ThermalInspector(props: Props) {
  const { r, tracked, reading, hi, lo, minute, depth, slab, add, summary } = props
  const t = useT()
  const s = useThermalText()
  const { compact, setInspectorOpen } = useWorkspace()
  const first = useRef<HTMLInputElement>(null)
  const gas = r && Math.round(r.metadata.gas_c[minute]) + ' °C'
  const high = Math.round(hi ?? 0) + ' °C', low = Math.round(lo ?? 0) + ' °C'
  const stats = r && <section className="thermal-stats">
    {!compact && <h3>{s.at} {minute} min</h3>}
    <dl>
      <dt>{t.gas.replace('{fire}', fireName[r.metadata.fire])}</dt><dd>{gas}</dd>
      <dt>{s.maximum}</dt><dd>{high}</dd>
      <dt>{s.minimum}</dt><dd>{low}</dd>
      <dt title={t.depthNote}>{s.depth}</dt><dd>{depth}</dd>
    </dl>
  </section>
  return <>
    <Inspector>
      <div className="thermal-inspector">
        {r && reading && <section className="thermal-reading">
          <h3><i style={{ borderColor: reading.color }} />{reading.name}</h3>
          <strong>{reading.temperature}</strong>
          <p>{reading.details}</p>
        </section>}
        {!compact && stats}
        <Tracking {...props} />
        <PinForm r={r} slab={slab} first={first} add={add} />
        {compact && stats}
        {slab && <p>{t.editor.slab}</p>}
      </div>
    </Inspector>
    {compact && summary && (r
      ? <section className="thermal-summary">
        <button onClick={() => setInspectorOpen(true)}>
          <span>{s.tracking} · {tracked.length} {s.of} {MAX_PINS}<Icon name="right" size={16} /></span>
          <span>Gas {gas}<span>{t.tmax} {high}</span><span>{t.tmin} {low}</span></span>
        </button>
        <button className="lab-button" onClick={() => {
          setInspectorOpen(true)
          requestAnimationFrame(() => first.current?.focus())
        }}><Icon name="plus" size={16} />{s.add}</button>
      </section>
      : <div className="thermal-summary"><Tracking {...props} /></div>)}
  </>
}
