import { barLabel } from './reinforcement'
import type { FormEvent } from 'react'
import { useEffect, useId, useMemo, useRef, useState } from 'react'
import type { EChartsType } from 'echarts/core'
import { locate } from './field'
import { useT } from './i18n'
import { isSlab } from './edges'
import { PIN_COLORS, pinLabel, type Pin } from './pins'
import { gasIso834, series } from './tt'
import type { SolverResult } from './types'

/** Fetch the chart only when a visible workspace has a result and at least one pin. */
const loadEcharts = () => import('./echartsSetup')

function Chart({ r, pins, minute }: { r: SolverResult; pins: Pin[]; minute: number }) {
  const t = useT()
  const tpl = isSlab(r.input) ? t.ttPointY : t.ttPoint // x is meaningless on the slab strip
  const box = useRef<HTMLDivElement>(null)
  const chart = useRef<EChartsType | null>(null)
  const [ready, setReady] = useState(false)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    let dead = false
    let ro: ResizeObserver | undefined
    void loadEcharts().then((echarts) => {
      if (dead || !box.current) return
      chart.current = echarts.init(box.current)
      ro = new ResizeObserver(() => chart.current?.resize())
      ro.observe(box.current)
      setReady(true)
    }, () => {
      if (!dead) setFailed(true)
    })
    return () => {
      dead = true
      ro?.disconnect()
      chart.current?.dispose()
      chart.current = null
    }
  }, [])

  const option = useMemo(() => {
    const { minutes, frames } = r
    const gas = Array.from({ length: minutes + 1 }, (_, m) => [m, gasIso834(m)])
    const line = { type: 'line' as const, showSymbol: false, animation: false }
    return {
      animation: false,
      // Canvas text ignores CSS: reuse the page font (set once in index.css).
      textStyle: { fontFamily: getComputedStyle(document.body).fontFamily },
      grid: { left: 56, right: 16, top: 16, bottom: 44 },
      tooltip: { trigger: 'axis' as const, axisPointer: { label: { formatter: ({ value }: { value: unknown }) => `${Math.round(Number(value))} min` } }, valueFormatter: (v: unknown) => `${Math.round(Number(v))} °C` },
      xAxis: { type: 'value' as const, name: t.ttTime, nameLocation: 'middle' as const, nameGap: 28, min: 0, max: minutes, axisLabel: { formatter: (v: number) => String(Math.round(v)) } },
      yAxis: { type: 'value' as const, name: t.ttTemp, nameLocation: 'middle' as const, nameGap: 40, min: 0, axisLabel: { formatter: (v: number) => String(Math.round(v)) } },
      series: [
        {
          ...line, id: 'gas', name: t.ttGas, data: gas, color: '#64748b', lineStyle: { type: 'dashed' as const, width: 1.5 },
          markLine: { silent: true, symbol: 'none', label: { formatter: '500 °C', position: 'insideEndTop' as const }, lineStyle: { color: '#0f172a', type: 'dashed' as const }, data: [{ yAxis: 500 }] },
        },
        ...pins.flatMap((p) => {
          const s = series(frames, r, minutes, p.x / 1000, p.y / 1000)
          return s ? [{ ...line, id: `pin${p.id}`, name: p.bar ? barLabel(p.bar, t.editor) : pinLabel(tpl, p), color: PIN_COLORS[p.color], lineStyle: { width: 2 }, data: s.map((v, m) => [m, v]) }] : []
        }),
        { ...line, id: 'now', data: [], markLine: { silent: true, symbol: 'none', label: { show: false }, lineStyle: { color: '#0f172a', width: 1 }, data: [] } },
      ],
    }
  }, [r, pins, t, tpl])

  useEffect(() => {
    if (ready) chart.current?.setOption(option, true)
  }, [ready, option])

  // Playback only moves the vertical line: a partial merge into the 'now' series.
  useEffect(() => {
    if (ready) chart.current?.setOption({ series: [{ id: 'now', markLine: { data: [{ xAxis: minute }] } }] })
  }, [ready, option, minute])

  if (failed) return <p role="alert" className="m-0 text-[13px] text-danger">{t.ttLoadError}</p>
  return (
    <div
      ref={box}
      role="img"
      aria-label={`${t.ttTitle}: ${pins.map((p) => p.bar ? barLabel(p.bar, t.editor) : pinLabel(tpl, p)).join('; ')}`}
      className="h-[260px] w-full"
    />
  )
}

/** Keyboard path to add a pin: x/y in mm, validated against the section. */
function PinForm({ r, onAdd }: { r: SolverResult | null; onAdd: (x: number, y: number) => void }) {
  const t = useT()
  const slab = !!r && isSlab(r.input)
  const id = useId()
  const [x, setX] = useState('')
  const [y, setY] = useState('')
  const [bad, setBad] = useState(false)
  const submit = (e: FormEvent) => {
    e.preventDefault()
    if (!r) return
    const nx = slab ? 5 : Number(x), ny = Number(y) // slab: any x inside the 10 mm strip
    if ((!slab && x === '') || y === '' || !locate(r, nx / 1000, ny / 1000)) return setBad(true)
    setBad(false)
    onAdd(nx, ny)
  }
  const field = (label: string, value: string, set: (v: string) => void) => (
    <label className="inline-flex items-center gap-1.5 text-xs text-slate-700">
      {label}
      <input type="number" inputMode="decimal" step="any" value={value} disabled={!r} aria-invalid={bad} aria-describedby={bad ? `${id}-err` : undefined}
        onChange={(e) => set(e.target.value)} className="h-8 w-20 rounded border border-slate-300 px-2 text-xs" />
    </label>
  )
  return (
    <form onSubmit={submit} className="flex flex-wrap items-center gap-2">
      {!slab && field(t.pinX, x, setX)}
      {field(t.pinY, y, setY)}
      <button type="submit" disabled={!r} className="h-8 cursor-pointer rounded border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 hover:bg-slate-100 disabled:opacity-50">{t.pinAdd}</button>
      {bad && <span id={`${id}-err`} role="alert" className="text-xs text-danger">{t.pinOutside}</span>}
    </form>
  )
}

/** Temperature-vs-time chart of the pinned points, plus the pin list (keyboard-reachable remove buttons). */
export function TtChart({ active, r, pins, minute, onAdd, onRemove }: {
  active: boolean
  r: SolverResult | null
  pins: Pin[]
  minute: number
  onAdd: (x: number, y: number) => void
  onRemove: (id: number) => void
}) {
  const t = useT()
  const tpl = r && isSlab(r.input) ? t.ttPointY : t.ttPoint
  if (!r || pins.length === 0) return (
      <div className="flex flex-col gap-2">
        <p className="m-0 text-[13px] text-slate-600">{t.ttEmpty}</p>
        <PinForm r={r} onAdd={onAdd} />
      </div>
    )
  return (
    <div className="flex flex-col gap-2">
      <h3 className="m-0 text-[13px] font-semibold">{t.ttTitle}</h3>
      {active && <Chart r={r} pins={pins} minute={minute} />}
      <ul className="m-0 flex list-none flex-wrap gap-x-4 gap-y-1 p-0 text-xs text-slate-700">
        {pins.map((p) => (
          <li key={p.id} className="inline-flex items-center gap-1.5">
            <span className="size-3 rounded-full" style={{ background: PIN_COLORS[p.color] }} aria-hidden="true" />
            {p.bar ? barLabel(p.bar, t.editor) : pinLabel(tpl, p)}
            <button
              type="button"
              aria-label={pinLabel(t.ttRemove, p) + (p.bar ? " · " + barLabel(p.bar, t.editor) : "")}
              onClick={() => onRemove(p.id)}
              className="flex size-8 cursor-pointer items-center justify-center rounded-full border-0 bg-transparent text-slate-700 hover:bg-slate-100 focus-visible:outline-2 focus-visible:outline-accent"
            ><span aria-hidden="true">✕</span></button>
          </li>
        ))}
      </ul>
      <PinForm r={r} onAdd={onAdd} />
    </div>
  )
}
