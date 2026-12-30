import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from 'react'
import { useLang, useT } from './i18n'
import { Icon } from './Icon'
import { Inspector, Segmented, useWorkspace } from './Workspace'
import { resistanceCurves, type Curve } from './resistanceCurves'
import { comparisons, directions, governing, type Check, type Comparison, type Failure, type Selection } from './resistance'
import './resistance.css'

type Series = Comparison['method'] | 'action' | 'failure'
type Legend = {
  kind: 'flexure' | 'shear'
  failure?: Failure
  selected?: Series
  highlight: (series?: Series) => void
  hold: (series?: Series) => void
  held?: Series
}

function useNumbers() {
  const { lang } = useLang()
  return useMemo(() => {
    const fixed = (digits: number) => new Intl.NumberFormat(lang, {
      minimumFractionDigits: digits, maximumFractionDigits: digits,
    }).format
    return {
      one: fixed(1), two: fixed(2),
      short: new Intl.NumberFormat(lang, { maximumFractionDigits: 2 }).format,
    }
  }, [lang])
}

const colours = { isotherm500: '#0075eb', shear: '#0075eb', zones: '#008774', action: '#d35219', failure: '#b53014' }

/** With no interactive legend, keep the document's fixed height and print the value of every series. */
export function Plot({ title, unit, curves, minute, seek, legend }: {
  title: string; unit: string; curves: Curve[]; minute: number; seek: (minute: number) => void; legend?: Legend
}) {
  const t = useT().results
  const fmt = useNumbers()
  const box = useRef<HTMLDivElement>(null)
  const gradient = useId()
  const [size, setSize] = useState({ width: 540, height: 196 })
  useEffect(() => {
    const observer = new ResizeObserver(([{ contentRect: { width, height } }]) => {
      if (width > 0 && height > 0) setSize({ width, height })
    })
    observer.observe(box.current!)
    return () => observer.disconnect()
  }, [])
  const duration = curves[0].values.length - 1
  const numbers = curves.flatMap(c => c.values.filter(v => v !== null))
  const low = Math.min(0, ...numbers), high = Math.max(0, ...numbers)
  const range = high - low || 1
  const magnitude = 10 ** Math.floor(Math.log10(range / 4))
  const step = [1, 2, 2.5, 5, 10].map(k => k * magnitude).find(v => v >= range / 4) ?? range
  const min = Math.floor(low / step), max = Math.ceil(high / step) || (min === 0 ? 1 : 0)
  const { width, height } = size
  const left = Math.max(34, 10 + Math.max(fmt.short(min * step).length, fmt.short(max * step).length) * 7)
  const span = Math.max(1, width - left - 38)
  const x = (m: number) => left + m * span / duration
  const y = (v: number) => 11 + (max - v / step) * (height - 37) / (max - min)
  const ticks = [...new Set([0, 1, 2, 3, 4].map(i => Math.round(i * duration / 4)))]
  const shear = legend?.kind === 'shear'
  const series = curves.map(c => {
    const key: Series = c.label === t.action ? 'action' : shear ? 'shear' : c.dashed ? 'zones' : 'isotherm500'
    const d = c.values.map((v, j) => v == null ? '' : (c.values[j - 1] == null ? 'M' : 'L') + x(j) + ' ' + y(v)).join(' ')
    const color = legend ? colours[key] : c.color
    return { key, d, color, label: c.label, value: c.values[minute], dashed: c.dashed }
  })
  const failure = legend?.failure?.status === 'failed' ? legend.failure.minute : undefined
  const demand = series.find(c => c.key === 'action')?.value
  const labels = new Map<Series, string>()
  if (legend) {
    for (const { key } of series) labels.set(key, key === 'isotherm500' ? '500 °C' : key === 'shear' ? t.annex : t[key])
    if (failure != null) labels.set('failure', t.failure)
  }
  const current = series[0].value
  const primary = series.filter(s => !s.dashed)
  const fill = legend && primary.length === 1 && !curves[0].values.includes(null)
  const active = legend?.selected
  return <div className={legend ? 'res-plot' : 'min-w-0'}>
    {legend ? <h3>{title}<span>{current == null ? '—' : fmt.two(current)}
      {primary.length > 1 && ' / ' + (primary[1].value == null ? '—' : fmt.two(primary[1].value))} <small>{unit}</small></span></h3>
      : <h3 className="mb-1 text-[15px] font-semibold">{title} <span className="text-xs font-normal text-slate-600">[{unit}]</span></h3>}
    <div ref={box} style={legend ? undefined : { height: 196 }} className="res-chart">
      <svg className={legend ? undefined : 'cursor-crosshair'} width="100%" height="100%"
        viewBox={'0 0 ' + width + ' ' + height} role="img" aria-label={title + ' · ' + unit + ' · ' + t.time}
        onClick={e => seek(Math.max(0, Math.min(duration, Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left - left) * duration / span))))}>
        <g fontSize="11" fill="#595e69">
          {ticks.map(m => <g key={m}>
            <line x1={x(m)} x2={x(m)} y1={11} y2={height - 26} stroke="#d6dfed" />
            <text x={x(m)} y={height - 8} textAnchor="middle">{m}{m === duration && ' min'}</text>
          </g>)}
          {Array.from({ length: max - min + 1 }, (_, i) => (min + i) * step).map(value => <g key={value}>
            <line x1={x(0)} x2={x(duration)} y1={y(value)} y2={y(value)} stroke={value ? '#d6dfed' : '#bcc6d8'} />
            <text textAnchor="end" x={left - 7} y={y(value) + 4}>{fmt.short(value)}</text>
          </g>)}
        </g>
        {fill && <>
          <defs><linearGradient id={gradient} x2="0" y2="1">
            <stop stopColor="#007aff" stopOpacity=".12" /><stop offset="1" stopColor="#007aff" stopOpacity=".01" />
          </linearGradient></defs>
          <path d={series[0].d + 'L' + x(duration) + ' ' + y(0) + 'H' + left + 'Z'} fill={'url(#' + gradient + ')'} />
        </>}
        {series.toSorted((a, b) => Number(a.key === active) - Number(b.key === active)).map(c =>
          <path key={c.label} d={c.d} fill="none" stroke={c.color} strokeLinejoin="round"
            strokeWidth={active === c.key ? 3 : c.key === 'action' ? 1.6 : 2}
            strokeDasharray={c.dashed ? (c.key === 'zones' ? '2 3' : '5 4') : undefined} />)}
        <line x1={x(minute)} x2={x(minute)} y1={11} y2={height - 26} stroke="#4c5264" strokeDasharray="3 3" />
        {series.map(c => c.value != null && (!legend || !c.dashed || active === c.key) &&
          <circle key={c.label} cx={x(minute)} cy={y(c.value)} r={4} stroke="white" fill={c.color} />)}
        {failure != null && demand != null && <path d="M0 -6 6 0 0 6 -6 0Z" fill={colours.failure} stroke="white"
          transform={'translate(' + x(failure) + ' ' + y(demand) + ') scale(' + (active === 'failure' ? 1.4 : 1) + ')'} />}
      </svg>
    </div>
    {legend ? <div className="res-legend" onKeyDown={e => {
      if (e.key === 'Escape') { legend.hold(); legend.highlight() }
    }}>
      {Array.from(labels, ([key, label]) => <button key={key} aria-pressed={legend.held === key}
        data-active={key === active} title={key === 'failure' && failure != null ? fmt.two(failure) + ' min' : undefined}
        onMouseEnter={() => legend.highlight(key)} onMouseLeave={() => legend.highlight()}
        onFocus={() => legend.highlight(key)} onBlur={() => legend.highlight()}
        onClick={() => { legend.highlight(); legend.hold(legend.held === key ? undefined : key) }}>
        <i data-series={key} style={{ color: colours[key] }} />{label}
      </button>)}
    </div> : <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
      {series.map(c => <span className="inline-flex items-center gap-1" key={c.label}>
        <span className="w-5 border-t-2" style={{ borderColor: c.color, borderStyle: c.dashed ? 'dashed' : 'solid' }} />
        {c.label} <b>{c.value == null ? t.unknown : fmt.short(c.value)}</b>
      </span>)}
    </div>}
  </div>
}

type View = 'overview' | 'section' | 'curves'

export function ResistancePanel({ check, minute, seek, slab, depth, view = 'overview', children }: {
  check: Check; minute: number; seek: (v: number) => void; slab: boolean
  depth?: number; view?: View; children?: ReactNode
}) {
  const t = useT().results
  const fmt = useNumbers()
  const { compact, inspectorOpen, setInspectorOpen, setModelTab, navigate } = useWorkspace()
  const [selection, setSelection] = useState<Selection>('auto')
  const [chosen, setChosen] = useState<'flexure' | 'shear'>()
  const [hover, highlight] = useState<Series>()
  const [held, hold] = useState<Series>()
  const selected = hover ?? held
  const rows = comparisons(check, minute)
  const summary = governing(rows)
  const iso = rows.find(row => row.method === 'isotherm500')
  const zones = rows.find(row => row.method === 'zones')
  const shear = rows.find(row => row.method === 'shear')
  const leader = summary.instant === 'shear' ? shear : summary.instant === 'unknown' ? undefined : iso
  const tab = chosen ?? (summary.global === 'shear' || (!iso && shear) ? 'shear' : 'flexure')
  const flexUnit = slab ? 'kN·m/m' : 'kN·m'
  const shearUnit = slab ? 'kN/m' : 'kN'
  const { flex, force, gaps } = useMemo(() => resistanceCurves(check, selection, t), [check, selection, t])
  const signs = directions(selection, check)
  const title = signs.length > 1 ? t.flexure + ' ±' : signs[0] === 'sagging' ? t.positive : t.negative
  const direction = <label className="res-direction">{t.direction}
    <select className="lab-field" value={selection} onChange={e => setSelection(e.target.value as Selection)}>
      {(['auto', 'sagging', 'hogging', 'both'] as const).map(s => <option value={s} key={s}>{t[s]}</option>)}
    </select>
  </label>
  const report = <button className="lab-button res-report" onClick={() => navigate('report')}>
    <Icon name="report" size={16} />{t.viewReport} · {minute} min
  </button>
  const duration = check.shear.points.length - 1
  const first = summary.global === 'survived' ? t.survived + ' ' + duration + ' min'
    : summary.global === 'unknown' ? t.unknown : fmt.two(summary.first) + ' min'
  const cause = summary.global === 'unknown' || summary.global === 'survived' ? '' : t[summary.global]
  const unsupported = check.isotherm500.points[0].sagging.status === 'slab_lateral_exposure'
  const noDemand = !rows.length
  const headline = unsupported ? t.unsupported : noDemand ? t.noDemand : cause
    ? t.global + ' · ' + cause + ' ' + t.at + ' ' + first : first
  const delta = leader?.capacity == null ? null : Math.abs(leader.capacity) - Math.abs(leader.action)
  const legend = { selected, highlight, hold, held }
  const summaryButton = <button className="res-summary" onClick={() => setInspectorOpen(true)}>
    <strong>{cause && <Icon name="warning" size={15} />}{headline}<Icon name="right" size={15} /></strong>
    {!unsupported && !noDemand && <span>
      {leader ? t[leader.method] : t.partial} · {minute} min
      <b className={summary.peak > 1 ? 'res-danger' : ''}>
        {leader && delta != null ? <>{fmt.one(summary.peak * 100)} % · {delta < 0 ? t.deficit : t.margin} {fmt.two(Math.abs(delta))} {leader === shear ? shearUnit : flexUnit}</> : t.unknown}
      </b>
    </span>}
  </button>
  const edit = <button className="lab-button" onClick={() => { setModelTab('actions'); navigate('model') }}>{t.editLoads}</button>
  const status = <div className="res-note">
    <strong>{unsupported ? t.unsupported : t.noDemand}</strong>
    {!unsupported && <p>{t.noDemandHint}</p>}
  </div>
  const amount = (v: number | null, unit: string) => v == null ? '—' : fmt.two(v) + ' ' + unit
  const short = compact || !inspectorOpen
  return <section className={'res-work res-' + view}>
    {short && !compact && <div className="res-strip">{summaryButton}{direction}</div>}
    {view !== 'curves' && <div className="res-drawing">{children}</div>}
    {compact && <div className="res-mobile">
      {summaryButton}
      {!unsupported && view !== 'section' && <Segmented label={t.capacity} value={tab} onChange={setChosen}
        options={[{ value: 'flexure', label: t.flexure, icon: 'resistance' }, { value: 'shear', label: t.shear, icon: 'resistance' }]} />}
    </div>}
    {!unsupported && view !== 'section' && <div className="res-plots">
      {(!compact || tab === 'flexure') && <Plot title={title} unit={flexUnit} curves={flex} minute={minute} seek={seek}
        legend={{ ...legend, kind: 'flexure', failure: iso?.failure }} />}
      {(!compact || tab === 'shear') && <Plot title={t.shear} unit={shearUnit} curves={force} minute={minute} seek={seek}
        legend={{ ...legend, kind: 'shear', failure: shear?.failure }} />}
    </div>}
    {view === 'curves' && <div className="res-details">
      {compact && direction}
      {unsupported || noDemand ? <>{status}{!unsupported && edit}</> :
        <ComparisonTable rows={rows} minute={minute} selected={selected} flexUnit={flexUnit} shearUnit={shearUnit}
          action={!inspectorOpen && !compact ? report : undefined} />}
      {compact && report}
    </div>}
    <Inspector>
      <div className="res-inspector">
        {unsupported || noDemand ? status : <>
          <div className="res-first">
            <h3>{cause && <Icon name="warning" size={16} />}{t.global}</h3>
            {cause ? <><strong>{fmt.two(summary.first)} <small>min</small></strong>
              <p>{cause}{summary.global === 'shear' && ' · ' + t.annex}</p></> : <strong className="res-state">{first}</strong>}
            {summary.partial && <p>{t.partial}</p>}
          </div>
          <p>{t.utilization} {minute} min</p>
          {[shear, iso].map(row => row && <CheckResult key={row.method} row={row}
            unit={row === shear ? shearUnit : flexUnit} zones={row === iso ? zones : undefined} />)}
        </>}
        {noDemand && !unsupported && <section>
          <h3>{t.capacity} · {minute} min</h3>
          <dl>{signs.map((sign, i) => <div key={sign}>
            <dt>{sign === 'sagging' ? t.positive : t.negative}</dt><dd>{amount(flex[i * 2].values[minute], flexUnit)}</dd>
            <dt>{t.reference}</dt><dd>{amount(flex[i * 2 + 1].values[minute], flexUnit)}</dd>
          </div>)}
          <dt>{t.shear}</dt><dd>{amount(force[0].values[minute], shearUnit)}</dd></dl>
        </section>}
        {gaps && !unsupported && <p role="status">{t.gap}</p>}
        <section>
          <h3>{t.layers}</h3>
          <dl><dt>{t.cutoff}</dt><dd>500 °C</dd>
            <dt>{t.depth}</dt><dd>{depth != null && Number.isFinite(depth) ? fmt.one(depth) + ' mm' : '—'}</dd>
          </dl>
        </section>
        <div className="res-controls">
          {selection !== 'auto' && <p>{t.visual}</p>}
          {!unsupported && direction}
          {noDemand && !unsupported ? edit : report}
        </div>
      </div>
    </Inspector>
  </section>
}

function CheckResult({ row, zones, unit }: { row: Comparison; zones?: Comparison; unit: string }) {
  const t = useT().results
  const fmt = useNumbers()
  const { capacity, action, ratio } = row
  const delta = capacity == null ? null : Math.abs(capacity) - Math.abs(action)
  const failed = ratio != null && ratio > 1
  return <section>
    <h3>{t[row.method]}<b className={failed ? 'res-danger' : ''}>{ratio == null ? t.unknown : fmt.one(ratio * 100) + ' %'}</b></h3>
    {ratio != null && <div className="res-meter" aria-hidden="true">
      <span style={{ width: Math.min(100, ratio * 100 / 1.2) + '%', background: failed ? 'var(--danger)' : 'var(--selection)' }} />
      <i>100 %</i>
    </div>}
    <dl>
      <dt>{t.action}</dt><dd>{fmt.two(action)} {unit}</dd>
      <dt>{t.capacity}</dt><dd>{capacity == null ? '—' : fmt.two(capacity) + ' ' + unit}</dd>
      {delta != null && (failed || row.method === 'shear') && <>
        <dt>{failed ? t.deficit : t.margin}</dt><dd className={failed ? 'res-danger' : 'res-pass'}>{fmt.two(Math.abs(delta))} {unit}</dd>
      </>}
      {zones && <><dt>{t.reference}</dt><dd>{zones.capacity == null ? '—' : fmt.two(zones.capacity) + ' ' + unit}</dd></>}
      {row.rating != null && <><dt>{t.rating}</dt><dd>R{row.rating}</dd></>}
    </dl>
  </section>
}

function ComparisonTable({ rows, minute, selected, flexUnit, shearUnit, action }: {
  rows: Comparison[]; minute: number; selected?: Series; flexUnit: string; shearUnit: string; action?: ReactNode
}) {
  const t = useT().results
  const fmt = useNumbers()
  const { compact } = useWorkspace()
  function failure(f: Failure) {
    if (f.status === 'fire_not_completed') return t.unknown
    if ('minute' in f) return fmt.two(f.minute) + ' min'
    if (f.status === 'survived') return t.survived + ' ' + f.through_min + ' min'
    return t.unknown + ' ' + t.from + ' ' + f.first_unknown_min + ' min'
  }
  const iso = rows.find(row => row.method === 'isotherm500')?.capacity
  const zones = rows.find(row => row.method === 'zones')?.capacity
  return <>
    <div className="res-heading"><h3>{t.compare} · {minute} min</h3>
      {action ?? (selected && !compact && <span>{t.selected} · {t[selected]}</span>)}
    </div>
    <div className="res-scroll">
      <table>
        <thead><tr><th>{t.method}</th><th>{t.action}</th><th>{t.capacity}</th><th>E / R</th>
          {!compact && <><th>{t.failure}</th><th>{t.class}</th></>}</tr></thead>
        <tbody>{rows.map(row => {
          const unit = row.method === 'shear' ? shearUnit : flexUnit
          return <tr key={row.method} data-active={row.method === selected}>
            <th scope="row">{compact && row.method === 'isotherm500' ? '500 °C' : t[row.method]}</th>
            <td>{fmt.two(row.action)} {unit}</td>
            <td>{row.capacity == null ? '—' : fmt.two(row.capacity) + ' ' + unit}</td>
            <td className={row.ratio != null && row.ratio > 1 ? 'res-danger' : ''}>
              {row.ratio == null ? t.unknown : fmt.two(row.ratio * 100) + ' %'}
            </td>
            {!compact && <><td>{failure(row.failure)}</td>
              <td>{row.rating != null ? 'R' + row.rating : row.threshold != null ? row.threshold + ' min' : '—'}</td></>}
          </tr>
        })}</tbody>
      </table>
    </div>
    {!compact && !action && iso != null && zones != null && <p>{t.difference} · {fmt.two(Math.abs(iso - zones))} {flexUnit}</p>}
    <p>{compact ? t.shortScope : t.scope}</p>
    {!compact && <p>{t.visual}</p>}
  </>
}
