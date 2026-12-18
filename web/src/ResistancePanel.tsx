import { useEffect, useMemo, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { comparisons, directions, governing, moment, shear, type Check, type Failure, type Selection } from './resistance'

type Curve = { label: string; color: string; values: (number | null)[]; dashed?: boolean }

function useFormat() {
  const { lang } = useLang()
  const formatter = useMemo(() => new Intl.NumberFormat(lang, { maximumFractionDigits: 2 }), [lang])
  return formatter.format
}

/** Use fixed margins for identical time axes in both charts, even with signed moments. */
function Plot({ title, unit, curves, minute, seek }: {
  title: string; unit: string; curves: Curve[]; minute: number; seek: (minute: number) => void
}) {
  const t = useT().results
  const fmt = useFormat()
  const box = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(540)
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => {
      if (entry.contentRect.width > 0) setWidth(entry.contentRect.width)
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
  const x = (m: number) => 56 + m * (width - 78) / duration
  const y = (v: number) => 155 - (v / step - min) * 142 / (max - min)
  const ticks = Array.from({ length: 5 }, (_, i) => Math.round(i * duration / 4))
  return <div ref={box} className="min-w-0">
    <h3 className="mb-1 text-[15px] font-semibold">{title} <span className="text-xs font-normal text-slate-600">[{unit}]</span></h3>
    <svg className="block w-full cursor-crosshair" height={196} role="img" aria-label={title + ' · ' + t.time}
      onClick={e => seek(Math.max(0, Math.min(duration, Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left - 56) * duration / (width - 78)))))}>
      <g fontSize="11" fill="#475569">
        {ticks.map(m => <g key={m}>
          <line x1={x(m)} x2={x(m)} y1="13" y2="155" stroke="#e2e8f0" />
          <text x={x(m)} y="171" textAnchor="middle">{m}</text>
        </g>)}
        <text x={x(duration / 2)} y="190" textAnchor="middle">{t.time}</text>
        {Array.from({ length: max - min + 1 }, (_, i) => (min + i) * step).map(value => <g key={value}>
          <line x1={x(0)} x2={x(duration)} y1={y(value)} y2={y(value)} stroke={value ? '#e2e8f0' : '#94a3b8'} />
          <text textAnchor="end" x="49" y={y(value) + 4}>{fmt(value)}</text>
        </g>)}
      </g>
      {curves.map(c => <path key={c.label} d={c.values.map((v, i) =>
        v === null ? '' : (c.values[i - 1] == null ? 'M' : 'L') + x(i) + ' ' + y(v)).join(' ')}
        fill="none" stroke={c.color} strokeWidth={2} strokeDasharray={c.dashed ? '6 4' : undefined} />)}
      <line x1={x(minute)} x2={x(minute)} y1={5} y2={155} stroke="#475569" strokeDasharray="3 3" />
      {curves.map(c => {
        const v = c.values[minute]
        return v !== null && <circle key={c.label} cx={x(minute)} cy={y(v)} r={4} stroke="white" fill={c.color} />
      })}
    </svg>
    <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
      {curves.map(c => <span className="inline-flex items-center gap-1" key={c.label}>
        <span className="w-5 border-t-2" style={{ borderColor: c.color, borderStyle: c.dashed ? 'dashed' : 'solid' }} />
        {c.label} <b>{c.values[minute] === null ? t.unknown : fmt(c.values[minute])}</b>
      </span>)}
    </div>
  </div>
}

export function ResistancePanel({ check, minute, seek, slab }: {
  check: Check; minute: number; seek: (v: number) => void; slab: boolean
}) {
  const t = useT().results
  const fmt = useFormat()
  const [selection, setSelection] = useState<Selection>('auto')
  const [tab, setTab] = useState<'flexure' | 'shear'>('flexure')
  const headers = [t.action, t.capacity, 'E/R', t.failure, t.class]
  const rows = comparisons(check, minute)
  const duration = check.shear.points.length - 1
  const summary = governing(rows)
  const flexUnit = slab ? 'kN·m/m' : 'kN·m'
  const shearUnit = slab ? 'kN/m' : 'kN'
  const failure = (f: Failure) => {
    if (f.status === 'failed') return fmt(f.minute) + ' min'
    if (f.status === 'survived') return t.survived + ' ' + f.through_min + ' min'
    return t.unknown + ' ' + t.from + ' ' + f.first_unknown_min + ' min'
  }
  const flex: Curve[] = []
  const force: Curve[] = [{ label: t.shear, color: '#1d4ed8', values: check.shear.points.map(p => shear(p.resistance_n)) }]
  for (const dir of directions(selection, check)) {
    const sign = dir === 'sagging' ? ' (+)' : ' (−)'
    flex.push({ label: '500 °C' + sign, color: '#1d4ed8', values: check.isotherm500.points.map(p => moment(p[dir])) })
    flex.push({ label: t.zones + sign, color: '#0f766e', dashed: true, values: check.zones.points.map(p => moment(p[dir])) })
  }
  for (const row of rows) {
    if (row.method === 'zones') continue
    const plot = row.method === 'shear' ? force : flex
    plot.push({ label: t.action, color: '#c2410c', dashed: true, values: Array(duration + 1).fill(row.action) })
  }
  const gaps = [...flex, ...force].some(c => c.values.includes(null)) || rows.some(r => r.failure.status === 'indeterminate')
  if (check.isotherm500.points[0].sagging.status === 'slab_lateral_exposure') return <p role="alert">{t.unsupported}</p>
  return <section className="min-w-0 rounded-xl border border-slate-200 bg-white p-4 sm:p-5">
    <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
      <h2 className="text-base font-semibold">{t.capacity} · {minute} min</h2>
      <label className="flex items-center gap-2 text-xs text-slate-600">{t.direction}
        <select className="lab-field w-auto" value={selection} onChange={e => setSelection(e.target.value as Selection)}>
          {(['auto', 'sagging', 'hogging', 'both'] as const).map(s => <option value={s} key={s}>{t[s]}</option>)}
        </select>
      </label>
    </div>
    {selection !== 'auto' && <p className="mb-3 text-xs text-slate-600">{t.visual}</p>}
    {gaps && <p role="status" className="mb-3 rounded-lg bg-amber-50 p-3 text-xs text-amber-900">{t.gap}</p>}
    <div className="mb-3 flex gap-2 md:hidden">
      {(['flexure', 'shear'] as const).map(key => <button key={key} className="lab-button" aria-pressed={tab === key} onClick={() => setTab(key)}>{t[key]}</button>)}
    </div>
    <div className={tab === 'shear' ? 'hidden md:block' : ''}>
      <Plot title={t.flexure} unit={flexUnit} curves={flex} minute={minute} seek={seek} />
    </div>
    <div className={tab === 'flexure' ? 'hidden md:mt-4 md:block md:border-t md:border-slate-200 md:pt-3' : ''}>
      <Plot title={t.shear} unit={shearUnit} curves={force} minute={minute} seek={seek} />
    </div>
    {rows.length > 0 && <>
      <div className="my-4 grid gap-3 rounded-lg bg-blue-50 p-3 text-sm text-blue-950 sm:grid-cols-2">
        {summary.partial && <strong className="sm:col-span-2">{t.partial}</strong>}
        <div><p className="text-xs">{t.global}</p><strong>{t[summary.global]}
          {summary.global === 'survived' ? ' ' + duration + ' min' : Number.isFinite(summary.first) && summary.global !== 'unknown' ? ' · ' + fmt(summary.first) + ' min' : ''}
        </strong></div>
        <div><p className="text-xs">{t.instant} · {minute} min</p><strong>{t[summary.instant]}
          {summary.instant !== 'unknown' && ' · ' + fmt(summary.peak * 100) + ' %'}
        </strong></div>
      </div>
      <div className="overflow-x-auto">
        <table className="w-full text-right text-xs max-sm:block">
          <caption className="mb-2 text-left text-sm font-semibold max-sm:block">{t.compare} · {minute} min</caption>
          <thead className="text-slate-600 max-sm:sr-only"><tr>{[t.method, ...headers].map(h =>
            <th key={h} className="px-2 py-2 first:text-left">{h}</th>)}</tr></thead>
          <tbody className="max-sm:block">{rows.map(row => {
            const values = [
              fmt(row.action),
              row.capacity === null ? t.unknown : fmt(row.capacity),
              row.ratio === null ? t.unknown : fmt(row.ratio * 100) + ' %',
              failure(row.failure),
              row.rating ? 'R' + row.rating : row.threshold ? row.threshold + ' min' : '—',
            ]
            return <tr key={row.method} className="border-t border-slate-200 max-sm:grid max-sm:grid-cols-3 max-sm:gap-y-2 max-sm:py-3">
              <th scope="row" className="px-2 text-left sm:py-2">{t[row.method]}<span className="block font-normal text-slate-600">{row.method === 'shear' ? shearUnit : flexUnit}</span></th>
              {values.map((value, i) => <td key={headers[i]} className="px-2">
                <span aria-hidden="true" className="block text-slate-600 sm:hidden">{headers[i]}</span>
                <span className={i === 2 && row.ratio !== null && row.ratio > 1 ? 'font-semibold text-danger' : ''}>{value}</span>
              </td>)}
            </tr>
          })}</tbody>
        </table>
      </div>
      <p className="mt-3 text-xs text-slate-600">{t.scope}</p>
    </>}
  </section>
}
