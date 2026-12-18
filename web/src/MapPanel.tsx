import type { Bar } from './reinforcement'
import { useEffect, useMemo, useRef, useState } from 'react'
import { COLORBAR_GRADIENT } from './field'
import { bottomExposed } from './edges'
import { HeatMap } from './HeatMap'
import { useT } from './i18n'
import type { SolverResult } from './types'
import { addPin, followBars, dropOutside, removePin, type Pin } from './pins'
import { TtChart } from './TtChart'
import { gasIso834 } from './tt'

const ids = new WeakMap<object, number>()
/** Stable small id of a result object (1, 2, 3, … in order of first sight). */
let lastId = 0
const resultId = (r: object) => ids.get(r) ?? (ids.set(r, ++lastId), lastId)

/** Width [px] the row keeps for the colour bar (~56), legend (120), two gaps (48) and the map's side label (32). */
const MAP_RESERVED = 256
const TICKS = [1200, 1000, 800, 600, 400, 200, 20]

export function MapPanel({ bars, r, computing, error }: { bars: Bar[] | null; r: SolverResult | null; computing: boolean; error: string | null }) {
  const t = useT()
  const [minute, setMinute] = useState(60)
  const [playing, setPlaying] = useState(false)
  const max = r?.minutes ?? 0
  const m = Math.min(minute, max)
  // Playback state derived: it ends by itself at the last minute (no effect needed).
  const running = playing && m < max
  const [tracked, setPins] = useState<Pin[]>([])
  // Preserve associations through incomplete fields, but never plot stale positions.
  const [previousBars, setPreviousBars] = useState(bars)
  const pins = bars ? tracked : tracked.filter(p => !p.bar)
  // The map is sized from the row it sits in: that row's width minus the colour bar, legend, gaps and side label.
  const row = useRef<HTMLDivElement>(null)
  const [maxW, setMaxW] = useState(MAP_RESERVED + 200)
  useEffect(() => {
    const el = row.current
    if (!el) return
    const ro = new ResizeObserver(() => {
      const cs = getComputedStyle(el)
      const inner = el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight)
      setMaxW(Math.max(200, Math.floor(inner - MAP_RESERVED)))
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  // Pins that fall outside a new section are dropped (adjusting state while rendering).
  // Keyed on a small per-result number, so no old result is kept alive in state; pins are
  // re-filtered on every new result, which is harmless when the section did not change.
  const [seen, setSeen] = useState(0)
  const rid = r ? resultId(r) : 0
  if (rid !== seen || previousBars !== bars) {
    setPreviousBars(bars)
    setSeen(rid)
    const next = bars ? followBars(tracked, bars) : tracked
    setPins(r && bars ? dropOutside(next, r) : next)
  }

  useEffect(() => {
    if (!running) return
    // One timeout per minute: the end is detected here (an event path), not in an effect on state.
    const id = setTimeout(() => {
      setMinute(m + 1)
      if (m + 1 >= max) setPlaying(false)
    }, 50)
    return () => clearTimeout(id)
  }, [running, m, max])

  const stats = useMemo(() => {
    if (!r) return null
    const n = r.nodes.length / 2
    let lo = Infinity, hi = -Infinity
    for (let k = m * n; k < (m + 1) * n; k++) {
      const v = r.frames[k]
      if (v < lo) lo = v
      if (v > hi) hi = v
    }
    return { lo, hi }
  }, [r, m])

  const toggle = () => {
    if (running) return setPlaying(false)
    if (m >= max) setMinute(0)
    setPlaying(true)
  }

  const d = r?.d500[m]
  const dd = (label: string, value: string, note?: string) => (
    <div className="flex flex-col gap-0.5">
      <dt className="text-xs text-slate-600">{label}</dt>
      <dd className="m-0 text-xl font-semibold">{value}</dd>
      {note && <span className="text-[11px] text-slate-600">{note}</span>}
    </div>
  )

  return (
    <section aria-labelledby="map-title" className="relative box-border flex min-w-0 flex-[999_1_560px] flex-col self-start overflow-hidden rounded-xl border border-slate-200 bg-white">
      {computing && (
        <div role="progressbar" aria-label={t.computing} className="absolute inset-x-0 top-0 h-[3px] overflow-hidden bg-slate-200">
          <div className="h-[3px] w-2/5 animate-indeterminate bg-accent" />
        </div>
      )}
      <div className="flex items-center justify-between gap-3 px-6 pt-5">
        <h2 id="map-title" className="m-0 text-[15px] font-semibold">{t.map}</h2>
        {computing && <span className="text-xs font-medium text-accent">{t.computing}</span>}
        {error && !computing && <span role="alert" className="text-xs text-danger">{t.errSolver}: {error}</span>}
      </div>

      <div ref={row} className="box-border flex min-h-[420px] flex-auto flex-wrap items-start justify-center gap-4 p-3 sm:p-6">
        {r && <HeatMap bars={bars ?? []} onBar={bar => setPins(addPin(tracked, bar.sampleX, bar.y, bar))} maxW={maxW} r={r} minute={m} pins={pins} onPin={(x, y) => setPins(addPin(tracked, x, y))} />}
        <div className="flex h-[360px] items-stretch gap-2" aria-hidden="true">
          <div className="w-4 rounded" style={{ background: COLORBAR_GRADIENT }} />
          <div className="flex flex-col justify-between text-xs text-slate-700">
            {TICKS.map((k) => <span key={k}>{k}</span>)}
          </div>
        </div>
        <div className="flex max-w-[120px] flex-col justify-center gap-1 text-xs text-slate-700">
          <span className="font-semibold">°C</span>
          <span className="inline-flex items-center gap-1.5">
            <svg width="24" height="6" aria-hidden="true"><line x1="0" y1="3" x2="24" y2="3" stroke="#0f172a" strokeWidth="2" strokeDasharray="6 4" /></svg>
            500 °C
          </span>
          <span className="inline-flex items-center gap-1.5">
            <svg width="24" height="6" aria-hidden="true"><line x1="0" y1="3" x2="24" y2="3" stroke="#0f172a" strokeWidth="1" strokeOpacity="0.55" /></svg>
            {t.isoLegend}
          </span>
        </div>
      </div>

      {!!bars?.length && <p className="px-6 pb-3 text-xs text-slate-600">{t.editor.tracking}</p>}
      <div className="flex flex-col gap-3.5 border-t border-slate-200 px-6 pb-5 pt-4">
        <div className="flex items-center gap-4">
          <button type="button" onClick={toggle} disabled={!r} aria-label={running ? t.pause : t.play}
            className="flex size-11 flex-none cursor-pointer items-center justify-center rounded-full border-0 bg-accent text-white hover:bg-accent-dark disabled:opacity-50">
            {running
              ? <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="2" width="3.5" height="12" fill="currentColor" /><rect x="9.5" y="2" width="3.5" height="12" fill="currentColor" /></svg>
              : <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2 L14 8 L4 14 Z" fill="currentColor" /></svg>}
          </button>
          <div className="flex min-w-0 flex-auto flex-col gap-1">
            <label htmlFor="in-t" className="sr-only">{t.time}</label>
            <input id="in-t" type="range" min={0} max={max} step={1} value={m} disabled={!r}
              onChange={(e) => { setPlaying(false); setMinute(Number(e.target.value)) }} className="h-6 w-full accent-accent" />
            <div className="flex justify-between text-[11px] text-slate-600">
              {[0, 1, 2, 3, 4].map((k) => <span key={k}>{Math.round((k * max) / 4)} min</span>)}
            </div>
          </div>
        </div>
        {r && stats && (
          <dl className="m-0 grid grid-cols-2 gap-3 sm:grid-cols-5">
            {dd(t.time, `${m} min`)}
            {dd(t.gas, `${Math.round(gasIso834(m))} °C`)}
            {dd(t.tmax, `${Math.round(stats.hi)} °C`)}
            {dd(t.tmin, `${Math.round(stats.lo)} °C`)}
            {Number.isNaN(d)
              ? dd(t.iso, '—', bottomExposed(r.outline, r.exposure) ? t.notReached : t.bottomUnexposed)
              : dd(t.iso, `${Math.round(d ?? 0)} mm`, t.depthNote)}
          </dl>
        )}
      </div>

      <div className="border-t border-slate-200 px-6 pb-5 pt-4">
        <TtChart r={r} pins={pins} minute={m} onAdd={(x, y) => setPins(addPin(tracked, x, y))} onRemove={(id) => setPins(removePin(tracked, id))} />
      </div>
    </section>
  )
}
