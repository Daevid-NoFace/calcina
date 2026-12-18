import { barLabel, rowsOf, type Bar } from './reinforcement'
import { useEffect, useMemo, useRef, useState, type InputHTMLAttributes, type ReactNode } from 'react'
import {
  DIM_KEYS, EXPOSURES, TEMPLATES, dimLines, drawOutline, fmt, isLocked, paint, paintAll, setDim, setDuration, switchTemplate, translateError,
  type BuilderState, type DimLine, type Exposure, type Inspected, type Template,
} from './builder'
import { useT } from './i18n'

const STYLE: Record<Exposure, { color: string; w: number; dash?: string }> = {
  fire: { color: '#c2410c', w: 5 },
  ambient: { color: '#94a3b8', w: 4 },
  adiabatic: { color: '#334155', w: 4, dash: '7 5' },
}
const ICON: Record<Template, string> = {
  rect: 'M6 4h12v16H6z',
  slab: 'M3 9h18v6H3z',
  tee: 'M3 5h18v5h-7v9h-4v-9H3z',
  i_beam: 'M5 4h14v4h-5v8h5v4H5v-4h5V8H5z',
}

const PANEL_W = 372
const MAX_H = 360
const M = { l: 64, r: 64, t: 40, b: 44 }

/** Scale and screen mapping of an outline [mm] inside the drawing frame. */
function fit(o: number[], panelWidth: number) {
  let W = 0, H = 0
  for (let i = 0; i < o.length; i += 2) {
    W = Math.max(W, o[i])
    H = Math.max(H, o[i + 1])
  }
  const aw = panelWidth - M.l - M.r
  const s = Math.min(aw / W, (MAX_H - M.t - M.b) / H)
  const height = Math.min(MAX_H, Math.max(200, Math.round(H * s + M.t + M.b)))
  const ox = M.l + (aw - W * s) / 2
  const oy = M.t + (height - M.t - M.b - H * s) / 2
  const r1 = (v: number) => Math.round(v * 10) / 10
  return { height, X: (x: number) => r1(ox + x * s), Y: (y: number) => r1(oy + (H - y) * s) }
}

const field = 'h-11 box-border rounded-lg px-3 font-[inherit] tabular-nums'

function NumberField({ id, label, unit, value, onChange, error, attrs }: {
  id: string; label: string; unit: string; value: string; onChange: (v: string) => void; error?: string
  attrs?: InputHTMLAttributes<HTMLInputElement>
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="font-medium text-slate-700">
        {label} <span className="font-normal text-slate-600">[{unit}]</span>
      </label>
      <input
        id={id}
        type="number"
        inputMode="numeric"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        aria-invalid={!!error}
        aria-describedby={error ? `err-${id}` : undefined}
        className={`${field} ${error ? 'border-2 border-danger' : 'border border-slate-300'}`}
        {...attrs}
      />
    </div>
  )
}


type Scene = NonNullable<ReturnType<typeof fit>>
const pt = (o: number[], s: Scene, i: number): [number, number] => [s.X(o[2 * i]), s.Y(o[2 * i + 1])]
const pathOf = (o: number[], s: Scene) => 'M' + Array.from({ length: o.length / 2 }, (_, i) => pt(o, s, i).join(' ')).join('L') + 'Z'
const seg = (o: number[], s: Scene, i: number): [number, number, number, number] => {
  const [x1, y1] = pt(o, s, i)
  const [x2, y2] = pt(o, s, (i + 1) % (o.length / 2))
  return [x1, y1, x2, y2]
}
/** Zigzag cut marks on both ends of the slab segment. */
function zigzag(o: number[], s: Scene): string {
  const top = s.Y(Math.max(o[1], o[3], o[5], o[7])), bottom = s.Y(0)
  let d = ''
  for (const x of [s.X(0), s.X(o[2])]) {
    d += `M${x} ${top}`
    let k = 0
    for (let y = top + 7; y < bottom + 7; y += 7) d += `L${x + (++k % 2 ? -6 : 6)} ${Math.min(y, bottom)}`
    d += `L${x} ${bottom}`
  }
  return d
}
/** Screen path of a dimension line: the line plus two end ticks. */
function dimPath(l: DimLine, s: Scene): string {
  if (l.orient === 'h') {
    const a = s.X(l.from), b = s.X(l.to), y = s.Y(l.at) + l.offset
    return `M${a} ${y}H${b}M${a} ${y - 4}V${y + 4}M${b} ${y - 4}V${y + 4}`
  }
  const a = s.Y(l.from), b = s.Y(l.to), x = s.X(l.at) + l.offset
  return `M${x} ${a}V${b}M${x - 4} ${a}H${x + 4}M${x - 4} ${b}H${x + 4}`
}
const dimCenter = (l: DimLine, s: Scene): [number, number] =>
  l.orient === 'h' ? [(s.X(l.from) + s.X(l.to)) / 2, s.Y(l.at) + l.offset] : [s.X(l.at) + l.offset, (s.Y(l.from) + s.Y(l.to)) / 2]

export function SectionPanel({ bars, selected, select, state, setState, insp, wasmFailed, last, meshOn, setMeshOn, projectBar, message, onDismiss }: {
  bars: Bar[]
  selected?: string
  select: (id: string) => void
  state: BuilderState
  setState: (s: BuilderState) => void
  /** Inspection of the current state; null until the wasm module has loaded. */
  insp: Inspected | null
  /** The wasm module failed to load. */
  wasmFailed: boolean
  /** Latest inspection that had an outline (drawn faded while the dimensions are invalid). */
  last: Inspected | null
  meshOn: boolean
  setMeshOn: (on: boolean) => void
  /** Open / save / link buttons, next to the title. */
  projectBar: ReactNode
  /** Error of the last open / link action (null = none). */
  message: string | null
  onDismiss: () => void
}) {
  const t = useT()
  const b = t.builder
  const [more, setMore] = useState(false)
  const [brush, setBrush] = useState<Exposure>('fire')
  const [hover, setHover] = useState(-1)
  const [focus, setFocus] = useState<string | null>(null)
  const [cotasOpen, setCotasOpen] = useState(false)
  const { template } = state

  const faded = !!insp && insp.outline.length === 0
  const geom = insp && insp.outline.length > 0 ? insp : last
  const defaults = geom?.defaults ?? []
  const exposure = state.exposure ?? defaults
  const outline = useMemo(() => (geom ? drawOutline(template, geom.outline) : []), [geom, template])
  const frame = useRef<HTMLDivElement>(null)
  const [panelWidth, setPanelWidth] = useState(PANEL_W)
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const w = entry.contentRect.width
      if (w) setPanelWidth(Math.min(PANEL_W, Math.max(288, Math.floor(w) - 2)))
    })
    observer.observe(frame.current!)
    return () => observer.disconnect()
  }, [])
  const scene = useMemo(() => (outline.length ? fit(outline, panelWidth) : null), [outline, panelWidth])
  const lines = useMemo(() => (outline.length ? dimLines(template, outline) : []), [outline, template])
  const n = outline.length / 2
  const steel = state.mechanical?.reinforcement
  const active = rowsOf(steel).find(x => x.id === selected)
  const width = Math.max(...outline.filter((_, i) => i % 2 === 0))
  const sx = template === 'slab' ? width / 1000 : 1
  const stirrup = steel?.stirrups
  const web = template === 'slab' ? 1000 : Number(state.dims.bw ?? state.dims.b)
  const height = Number(state.dims.h)
  const names = (template === 'i_beam' ? (n === 12 ? b.edgeNames.i12 : b.edgeNames.i8) : b.edgeNames[template]).split('|')
  const err = insp && !insp.ok ? translateError(insp.code, insp.params, t, template) : null
  // A blank field is "incomplete": the calculation stays blocked, but no error shows while it has focus.
  const blank = (key: string) => (key === 'duration' ? state.duration : (state.dims[key] ?? '')).trim() === ''
  const quiet = (key: string) => blank(key) && focus === key
  const durationErr = err?.fields.includes('duration') && !quiet('duration') ? err.message : undefined
  const banner = err && !err.fields.includes('duration') && !(err.fields.length > 0 && err.fields.every(quiet)) ? fmt(b.invalid, { message: err.message }) : null
  const bad = (key: string) => !!err?.fields.includes(key) && !quiet(key)
  const dimErr = !!err && err.fields.some((k) => k !== 'duration' && bad(k))
  const hv = hover < n ? hover : -1

  const edgeText = (i: number) => {
    const text = fmt(b.edgeLine, { n: i + 1, name: names[i] ?? '', exposure: b.brushShort[exposure[i] ?? 'fire'] })
    return isLocked(template, i) ? fmt(b.edgeLocked, { text }) : text
  }
  const doPaint = (i: number) => setState(paint(state, defaults, i, brush))

  const mesh = useMemo(() => {
    if (!scene || !insp?.ok || !meshOn || template === 'slab' || insp.meshTriangles.length === 0) return ''
    const p = (k: number) => `${scene.X(insp.meshNodes[2 * k] * 1000)} ${scene.Y(insp.meshNodes[2 * k + 1] * 1000)}`
    let d = ''
    for (let k = 0; k < insp.meshTriangles.length; k += 3) {
      d += `M${p(insp.meshTriangles[k])}L${p(insp.meshTriangles[k + 1])}L${p(insp.meshTriangles[k + 2])}Z`
    }
    return d
  }, [scene, insp, meshOn, template])

  const chip = (on: boolean) =>
    `inline-flex min-h-11 cursor-pointer items-center gap-1.5 rounded-full border px-4 text-[13px] font-semibold ${on ? 'border-slate-900 bg-slate-900 text-white' : 'border-slate-300 bg-white text-slate-700'}`
  const hit = 'cursor-pointer'

  return (
    <section aria-labelledby="sec-title" className="box-border flex w-full min-w-0 flex-none flex-col gap-4 rounded-xl border border-slate-200 bg-white p-3 sm:p-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="sec-title" className="m-0 text-[15px] font-semibold">{t.section}</h2>
        {projectBar}
      </div>
      {message && (
        <div role="alert" className="flex items-start justify-between gap-2 rounded-lg border border-red-200 bg-red-50 px-3 py-2.5 text-[13px] font-medium text-red-800">
          <span>{message}</span>
          <button type="button" onClick={onDismiss} aria-label={b.project.dismiss} className="-my-2 -mr-2 inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center border-0 bg-transparent text-red-800 focus-visible:outline-2 focus-visible:outline-accent">
            <span aria-hidden="true">✕</span>
          </button>
        </div>
      )}

      <div role="group" aria-label={b.templateGroup} className="flex flex-wrap gap-2">
        {TEMPLATES.map((k) => (
          <button key={k} type="button" aria-pressed={template === k} className={chip(template === k)} onClick={() => { setHover(-1); setState(switchTemplate(state, k)) }}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round" aria-hidden="true"><path d={ICON[k]} /></svg>
            {b.templates[k]}
          </button>
        ))}
      </div>

      <div role="group" aria-label={b.brushGroup} className="flex flex-wrap items-center gap-2">
        {EXPOSURES.map((k) => (
          <button
            key={k}
            type="button"
            aria-pressed={brush === k}
            onClick={() => setBrush(k)}
            className={`inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-lg px-3 text-[13px] ${brush === k ? 'border-2 border-accent bg-blue-50' : 'border border-slate-300 bg-white'}`}
          >
            <svg width="26" height="10" aria-hidden="true"><line x1="2" y1="5" x2="24" y2="5" stroke={STYLE[k].color} strokeWidth={STYLE[k].w} strokeDasharray={STYLE[k].dash} strokeLinecap="round" /></svg>
            {b.brushes[k]}
          </button>
        ))}
        <button type="button" onClick={() => setState(paintAll(state, defaults, brush))} disabled={!geom || faded}
          className="min-h-11 cursor-pointer rounded-lg border border-slate-900 bg-slate-900 px-3.5 text-[13px] font-medium text-white disabled:opacity-50">{b.applyAll}</button>
      </div>

      <div ref={frame} className="overflow-x-auto">
      {scene && geom ? (
        <div className="relative mx-auto box-border max-w-full flex-none rounded-lg border border-slate-200 bg-slate-50" style={{ width: panelWidth, minWidth: panelWidth, height: scene.height + 2 }}>
          <svg role="group" aria-label={b.drawing} width={panelWidth} height={scene.height} className="block overflow-visible">
            <defs>
              <clipPath id="clip-sec"><path d={pathOf(outline, scene)} /></clipPath>
            </defs>
            <g style={{ opacity: faded ? 0.35 : 1 }}>
              <path d={pathOf(outline, scene)} fill="#e2e8f0" />
              {mesh && <path d={mesh} clipPath="url(#clip-sec)" stroke="#64748b" strokeOpacity={0.5} strokeWidth={0.5} fill="none" />}
              {template === 'slab' && <path d={zigzag(outline, scene)} fill="none" stroke="#334155" strokeWidth={1.5} />}
              {Array.from({ length: n }, (_, i) => {
                const [x1, y1, x2, y2] = seg(outline, scene, i)
                const kind = exposure[i] ?? 'fire'
                const st = STYLE[kind]
                const locked = isLocked(template, i)
                return (
                  <g key={i}>
                    <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={st.color} strokeWidth={st.w + (hv === i ? 2 : 0)} strokeDasharray={st.dash} strokeLinecap="round" />
                    <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="transparent" strokeWidth={18} className={locked || faded ? '' : hit}
                      onClick={() => !faded && doPaint(i)} onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(-1)} />
                  </g>
                )
              })}
              {stirrup && !faded && insp?.ok && Number.isFinite(stirrup.legs) && (() => {
                const a = stirrup.cover_mm + stirrup.diameter_mm / 2
                const span = (web - 2 * a) * sx
                if (!(span > 0 && height > 2 * a && a > 0 && stirrup.legs >= 2 && stirrup.legs * stirrup.diameter_mm < web)) return null
                const x = scene.X((width - span) / 2), y = scene.Y(height - a)
                const w = scene.X((width + span) / 2) - x, h = scene.Y(a) - y
                // Once the pitch falls below a pixel, draw at pixel resolution.
                const legs = Math.min(stirrup.legs, Math.max(2, Math.ceil(w) + 1))
                return <g stroke="#64748b" fill="none" strokeWidth={2} pointerEvents="none">
                  <rect x={x} y={y} width={w} height={h} rx={5} />
                  {Array.from({ length: legs - 2 }, (_, k) => {
                    const xx = x + w * (k + 1) / (legs - 1)
                    return <line key={k} x1={xx} x2={xx} y1={y} y2={y+h} />
                  })}
                </g>
              })()}
              {bars.map(bar => <circle key={bar.key} cx={scene.X(bar.x * sx)} cy={scene.Y(bar.y)}
                r={Math.max(4, (scene.X(bar.diameter) - scene.X(0)) / 2)}
                fill={bar.row === selected ? '#1d4ed8' : '#334155'} stroke="white" strokeWidth={1}
                role="button" tabIndex={0} aria-label={barLabel(bar, t.editor)} aria-pressed={bar.row === selected}
                className="cursor-pointer" onClick={() => select(bar.row)}
                onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); select(bar.row) } }}>
                <title>{barLabel(bar, t.editor)}</title>
              </circle>)}
            </g>
            <g style={{ opacity: faded ? 0.35 : 1 }} fill="none" stroke="#475569" strokeWidth={1}>
              {lines.filter((l) => !l.noLine).map((l) => <path key={l.key} d={dimPath(l, scene)} />)}
            </g>
          </svg>
          {active && <label className="absolute left-1 flex items-center gap-1 rounded bg-slate-50 text-xs font-semibold text-accent"
            style={{ top: active.face === 'bottom' ? scene.height - 38 : 4 }}>
            <span>a</span>
            <input aria-label={t.editor.axis + ' [mm]'} type="number" step="any"
              className="h-8 w-14 rounded-lg border border-accent bg-white px-1 text-center"
              value={Number.isFinite(active.row.a_mm) ? active.row.a_mm : ''}
              onChange={e => {
                const a_mm = e.currentTarget.valueAsNumber
                const rows = steel![active.face]!.map(r => r === active.row ? { ...r, a_mm } : r)
                setState({ ...state, mechanical: { ...state.mechanical, reinforcement: { ...steel, [active.face]: rows } } })
              }} />mm
          </label>}
          {lines.map((l) => {
            const [cx, cy] = dimCenter(l, scene)
            return (
              <div key={l.key} className="contents">
              <input
                type="number"
                inputMode="decimal"
                aria-label={`${b.dims[l.key as keyof typeof b.dims]} [mm]`}
                value={state.dims[l.key] ?? ''}
                onChange={(e) => setState(setDim(state, l.key, e.target.value))}
                aria-invalid={bad(l.key)}
                aria-describedby={bad(l.key) ? 'builder-banner' : undefined}
                className={`absolute box-border h-9 w-16 -translate-x-1/2 -translate-y-1/2 rounded-lg bg-white px-1 text-center text-xs font-medium tabular-nums ${bad(l.key) ? 'border-2 border-danger' : 'border border-slate-400'}`}
                style={{ left: cx, top: cy }}
                onFocus={() => setFocus(l.key)}
                onBlur={() => setFocus(null)}
              />
              {l.noLine && <span className="pointer-events-none absolute -translate-x-1/2 whitespace-nowrap text-[11px] text-slate-600" style={{ left: cx, top: cy + 20 }}>{b.noWeb}</span>}
              </div>
            )
          })}
        </div>
      ) : (
        <div role={wasmFailed ? 'alert' : 'status'} className={`flex h-[200px] items-center justify-center rounded-lg border bg-slate-50 px-4 text-center text-[13px] ${wasmFailed ? 'border-red-200 text-red-800' : 'border-slate-200 text-slate-600'}`}>{wasmFailed ? b.loadError : b.loading}</div>
      )}
      </div>

      <p aria-live="polite" className="m-0 -mt-2 min-h-5 text-[13px] text-slate-700">{hv >= 0 ? edgeText(hv) : ''}</p>
      {banner && <div id="builder-banner" role="alert" className="rounded-lg border border-red-200 bg-red-50 px-3 py-2.5 text-[13px] font-medium text-red-800">{banner}</div>}
      {state.notice && <div role="status" className="rounded-lg border border-blue-200 bg-blue-50 px-3 py-2.5 text-[13px] text-blue-900">{b.notice}</div>}
      {template === 'slab' && <p className="m-0 text-[13px] text-slate-700">{bars.length ? t.editor.slab : b.slabNote}</p>}

      <div className="flex items-center gap-3">
        <button type="button" aria-pressed={meshOn} onClick={() => setMeshOn(!meshOn)} className={chip(meshOn)}>{b.meshToggle}</button>
        {meshOn && insp && insp.nodes > 0 && <span className="text-[13px] text-slate-700">{fmt(b.nodes, { n: insp.nodes })}</span>}
      </div>

      {n > 0 && (
        <div>
          <div className="mb-2 font-medium text-slate-700">{b.edgesTitle} <span className="font-normal text-slate-600">· {b.edgesHint}</span></div>
          <ul className="m-0 grid list-none grid-cols-1 gap-1.5 p-0 sm:grid-cols-2">
            {Array.from({ length: n }, (_, i) => {
              const st = STYLE[exposure[i] ?? 'fire']
              const locked = isLocked(template, i)
              return (
                <li key={i}>
                  <button
                    type="button"
                    disabled={locked || faded}
                    aria-label={edgeText(i)}
                    onClick={() => doPaint(i)}
                    onMouseEnter={() => setHover(i)}
                    onMouseLeave={() => setHover(-1)}
                    onFocus={() => setHover(i)}
                    onBlur={() => setHover(-1)}
                    className={`flex min-h-11 w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs leading-tight disabled:cursor-not-allowed disabled:bg-slate-100 ${hv === i ? 'border-2 border-accent' : 'border border-slate-300'} bg-white`}
                  >
                    <svg width="22" height="10" aria-hidden="true" className="flex-none"><line x1="2" y1="5" x2="20" y2="5" stroke={st.color} strokeWidth={4} strokeDasharray={st.dash} strokeLinecap="round" /></svg>
                    <span>{edgeText(i)}</span>
                  </button>
                </li>
              )
            })}
          </ul>
        </div>
      )}

      <details open={cotasOpen || dimErr} onToggle={(e) => { if (!dimErr) setCotasOpen(e.currentTarget.open) }} className="rounded-lg border border-slate-200 px-3 py-2">
        <summary className="min-h-8 cursor-pointer font-medium text-slate-700">{b.cotas}</summary>
        <div className="grid grid-cols-2 gap-3 pt-3">
          {DIM_KEYS[template].map((k) => (
            <div key={k} className="flex flex-col gap-1">
              <NumberField id={`in-${k}`} label={b.dims[k as keyof typeof b.dims]} unit="mm" value={state.dims[k] ?? ''}
                onChange={(v) => setState(setDim(state, k, v))} error={bad(k) ? err?.message : undefined} attrs={{ onFocus: () => setFocus(k), onBlur: () => setFocus(null) }} />
              {bad(k) && <p id={`err-in-${k}`} className="m-0 text-[13px] text-danger">{err?.message}</p>}
            </div>
          ))}
        </div>
      </details>

      <NumberField id="in-d" label={t.duration} unit="min" value={state.duration} onChange={(v) => setState(setDuration(state, v))} error={durationErr} attrs={{ step: 15, min: 15, max: 240, onFocus: () => setFocus('duration'), onBlur: () => setFocus(null) }} />
      {durationErr && <p id="err-in-d" role="alert" className="-mt-2 m-0 text-[13px] text-danger">{durationErr}</p>}

      <div className="flex flex-col gap-1 border-t border-slate-200 pt-4">
        <span className="text-xs font-semibold text-slate-700">{t.hypTitle}</span>
        <span className="text-xs leading-relaxed text-slate-600">{t.hyp}</span>
      </div>

      <div role="note" className="flex gap-2 rounded-lg border border-amber-300 bg-amber-50 p-3 text-xs leading-relaxed text-amber-900">
        <span aria-hidden="true" className="text-base leading-none">⚠</span>
        <div className="flex flex-col gap-1">
          <strong>{t.spallingTitle}</strong>
          <span id="spalling-text">{more ? t.spallingLong : t.spallingShort}</span>
          <button
            type="button"
            aria-expanded={more}
            aria-controls="spalling-text"
            onClick={() => setMore(!more)}
            className="min-h-8 w-fit cursor-pointer border-0 bg-transparent p-0 text-left text-xs font-semibold text-amber-900 underline focus-visible:outline-2 focus-visible:outline-accent"
          >{more ? t.spallingLess : t.spallingMore}</button>
        </div>
      </div>
    </section>
  )
}
