import { useMemo, useState } from 'react'
import { isotherm } from './isotherms'
import { FireCycle } from './FireWorkspace'
import type { AciCheck } from './AciPanel'
import { ResistancePanel } from './ResistancePanel'
import type { Check } from './resistance'
import { barLabel, type Bar } from './reinforcement'
import { bottomExposed, isSlab } from './edges'
import { sampleAt } from './field'
import { ThermalDrawing } from './HeatMap'
import { useLang, useT } from './i18n'
import type { SolverResult } from './types'
import { addPin, PIN_COLORS, removePin, type Pin, type TrackedPin } from './pins'
import { TtChart } from './TtChart'
import { Timeline, usePlayback } from './Timeline'
import { Inspector, Segmented, SidebarSlot, ToolbarSlot, useWorkspace } from './Workspace'
import { ThermalInspector, type Reading } from './ThermalInspector'
import { initialLayers, sampleFrame } from './thermal'
import { useThermalText } from './thermalText'
import './thermal.css'

type View = 'overview' | 'section' | 'curves'

export function MapPanel({ aci, active, resistance, check, bars, r, computing, error, minute, setMinute, tracked, setPins,
  pendingOutline, pendingSlab, duration }: {
  aci?: AciCheck
  active: boolean
  resistance: boolean
  check?: Check | null
  bars: Bar[] | null
  r: SolverResult | null
  computing: boolean
  error: string | null
  minute: number
  setMinute: (minute: number) => void
  tracked: TrackedPin[]
  setPins: (pins: TrackedPin[]) => void
  pendingOutline?: Float64Array
  pendingSlab?: boolean
  duration?: number
}) {
  const t = useT()
  const es = useLang().lang === 'es'
  const cycle = r?.metadata.annex_a
  const s = useThermalText()
  const { compact, inspectorOpen, setInspectorOpen, selectedBar, selectBar, navigate, setModelTab, setNavOpen, problem } = useWorkspace()
  const [pointId, setPointId] = useState<number>()
  const [view, setView] = useState<View>('overview')
  const [layers, setLayers] = useState(initialLayers)
  const max = r?.minutes ?? (Number.isFinite(duration) ? Number(duration) : 0)
  const m = Math.min(minute, max)
  const playback = usePlayback(active && !!r, m, max, setMinute)
  const pins = useMemo(() => tracked.filter((p): p is Pin => !p.pending && (!!bars || !p.bar)), [tracked, bars])
  const data = useMemo(() => active && r ? sampleFrame(r, m, bars ?? []) : null, [active, r, m, bars])
  const slab = useMemo(() => r ? isSlab(r.input) : !!pendingSlab, [r, pendingSlab])
  const currentContour = useMemo(() => cycle && data && r && isotherm(data.frame,r,500).length > 0, [cycle,data,r])
  if (!active) return null

  const bar = bars?.find(b => b.key === selectedBar?.key)
  const point = bar ? undefined : pins.find(p => !p.bar && p.id === pointId)
  const selected = bar ? pins.find(p => p.bar?.key === bar.key) : point
  const temperatures = new Map<number, string>()
  if (r && data) for (const p of pins) {
    temperatures.set(p.id, s.temp(sampleAt(r, data.frame, p.x / 1000, p.y / 1000)))
  }
  let reading: Reading | undefined
  const location = bar || point
  if (location && data) {
    const details = (bar ? 'Ø' + s.mm(bar.diameter) + ' · ' : '') +
      (slab && !bar ? '' : 'x ' + s.mm(location.x) + ' · ') + 'y ' + s.mm(location.y) + ' mm'
    const name = 'id' in location ? s.pinName(location) : s.barName(location, 'full')
    const temperature = 'id' in location ? temperatures.get(location.id) ?? '—'
      : s.temp(data.samples.find(sample => sample.bar.key === location.key)?.temp)
    reading = { name, short: bar ? s.barName(bar) : name, details, temperature,
      color: selected ? PIN_COLORS[selected.color] : 'var(--selection)' }
  }
  function choose(b?: Bar, id?: number) {
    selectBar(b)
    setPointId(id)
  }
  function onPin(x: number, y: number) {
    const next = addPin(tracked, x, y)
    setPins(next)
    choose(undefined, next.at(-1)?.id)
  }
  function onBar(b: Bar) {
    choose(b)
    setPins(addPin(tracked, b.sampleX, b.y, b))
  }
  function remove(id: number) {
    if (pointId === id) setPointId(undefined)
    setPins(removePin(tracked, id))
  }
  const layer = (key: keyof typeof layers, label: string) => <label>
    <input type="checkbox" checked={layers[key]} onChange={e => setLayers({ ...layers, [key]: e.target.checked })} />
    {label}
  </label>
  const controls = cycle && <div className="fire-layers">
    <strong>500 °C</strong>
    {layer('damage', es?'Daño acumulado':'Accumulated damage')}
    {layer('permanent', es?'Contorno permanente':'Permanent outline')}
    {layer('iso', es?'Isoterma actual':'Current isotherm')}
    {!currentContour && <small>{es?'Sin isoterma actual':'No current isotherm'}</small>}
  </div>
  const depth = !r ? '—' : Number.isFinite(r.d500[m]) ? s.decimal(r.d500[m]) + ' mm'
    : cycle ? (es?'Sin corte en el eje':'No centreline crossing') : bottomExposed(r.outline, r.exposure) ? s.before : t.bottomUnexposed
  const setbacks = resistance && layers.zones ? check?.zones?.setbacks_m[m] : undefined
  const outline = r?.outline ?? pendingOutline
  const noCheck = resistance && !(check && r && bars?.length)
  const drawing = outline?.length && !error
    ? <ThermalDrawing {...{ r, outline, slab, data, layers, depth, pins, reading, bar, setbacks, onPin, onBar }}
        bars={bars ?? []} minute={m} point={point} enlarged={view === 'section'}
        expand={noCheck ? undefined : () => setView(view === 'section' ? 'overview' : 'section')} clear={() => choose()} />
    : <p className="app-status" role={error ? 'alert' : 'status'}>{error || t.computing}</p>
  const model = () => {
    setModelTab(error ? 'section' : 'reinforcement')
    navigate('model')
    setInspectorOpen(!compact || !!error)
    requestAnimationFrame(() => document.querySelector<HTMLElement>('.app-views button[aria-pressed=true]')?.focus())
  }
  // No outline and no error: the solver is still loading, so there is nothing to fix yet.
  const fallback = !outline && !error ? null : <div className="thermal-fallback" role="status">
    <p>{error ? error : !bars ? problem || t.results.invalid : !bars.length ? t.results.noBars :
      check === null ? t.results.error : t.results.calculating}</p>
    {(error || !bars?.length || check === null) && <button className="lab-button" onClick={model}>
      {error ? t.editor.model : bars?.length === 0 ? s.addBars : s.editBars}
    </button>}
  </div>
  // A geometry error has no time domain. Keep the saved minute for the corrected model.
  if (!outline && error) return <>{drawing}<Inspector>{fallback}</Inspector>{!inspectorOpen && fallback}</>
  return <>
    {!noCheck && <ToolbarSlot>
      <Segmented<View> label={t.shell.views} value={cycle && resistance && view === 'curves' ? 'overview' : view} options={[
        { value: 'overview', label: t.shell.overview, icon: 'overview' },
        { value: 'section', label: t.section, icon: 'section' },
        ...(!cycle || !resistance ? [{ value: 'curves', label: resistance ? t.shell.curves : t.shell.history, icon: 'resistance' } as const] : []),
      ]} onChange={setView} />
    </ToolbarSlot>}
    <SidebarSlot>
      <div className="thermal-nav">
        <fieldset>
          <legend>{t.shell.layers}</legend>
          {!cycle && layer('iso', t.iso)}
          {layer('others', s.others)}
          {resistance && !noCheck ? !cycle && layer('zones', s.zones) : layer('tracking', s.tracking)}
          {!!bars?.length && layer('bars', t.editor.reinforcement)}
          {layer('dimensions', s.dimensions)}
        </fieldset>
        {!!data?.samples.length && <>
          <h3>{s.bars}</h3>
          {data.samples.map(({ bar: b, temp, color }) =>
            <button key={b.key} title={barLabel(b, t.editor)} aria-pressed={b.key === bar?.key}
              onClick={() => {
                onBar(b)
                if (window.matchMedia('(max-width: 1139px)').matches) setNavOpen(false)
              }}>
              <i className="thermal-dot" style={{ background: color }} />{s.barName(b)}<span>{s.temp(temp)}</span>
            </button>)}
        </>}
      </div>
    </SidebarSlot>
    <Timeline {...playback} disabled={!r} />
    {resistance ? check && r && bars?.length
      ? cycle ? <div className="fire-page">
          <FireCycle r={r} check={check} minute={m} seek={playback.seek} resistance
            map={view === 'section' ? drawing : undefined}>
            {view === 'section' && controls}
          </FireCycle>
          <Inspector><div className="model-panel">
            <h2>{s.bars} · {m} min</h2>
            {data?.samples.map(({bar,temp}) => <div key={bar.key} className="model-line">{s.barName(bar)}<b>{s.temp(temp)}</b></div>)}
            <button className="lab-button" onClick={()=>{setModelTab('actions');navigate('model')}}>{t.results.editLoads}</button>
          </div></Inspector>
        </div> : <ResistancePanel check={check} minute={m} seek={playback.seek} slab={isSlab(r.input)} view={view} depth={r.d500[m]}>
          {drawing}
        </ResistancePanel>
      : <section className="thermal-work">
          {drawing}
          <Inspector>{fallback}</Inspector>
          {!inspectorOpen && fallback}
        </section>
      : <section className={'thermal-work' + (view === 'overview' && r ? ' with-history' : '')} aria-busy={computing}>
          {cycle && view === 'overview'
            ? <div className="fire-page"><FireCycle r={r} check={aci ?? check} minute={m} seek={playback.seek} map={drawing}>{controls}</FireCycle></div>
            : (view !== 'curves' || !r) && <>{controls}{drawing}</>}
          <ThermalInspector {...{ r, slab, reading, tracked, depth, temperatures, remove }}
            selected={selected?.id} minute={m} hi={data?.hi} lo={data?.lo} summary={view !== 'section' || !r}
            select={p => choose(p.bar, p.bar ? undefined : p.id)} add={onPin} />
          {view !== 'section' && (!cycle || view === 'curves') && r && <TtChart r={r} minute={m} pins={pins} selected={selected?.id} seek={playback.seek} />}
        </section>}
  </>
}
