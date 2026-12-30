import { useCanvasNavigation, type View } from './CanvasNavigation'
import { FireEditor, type CycleProps } from './FireWorkspace'
import { fireName } from './projectV3'
import { barLabel, rowsOf, type Bar } from './reinforcement'
import { useEffect, useMemo, useRef, useState } from 'react'
import {
  DIM_KEYS, EXPOSURES, TEMPLATES, dimLines, drawOutline, fmt, isLocked, paint, paintAll, setDim, setDuration, switchTemplate, translateError,
  type BuilderState, type DimLine, type Exposure, type Inspected, type Template,
} from './builder'
import { useLang, useT } from './i18n'
import { Icon } from './Icon'
import { Inspector, Segmented, SidebarSlot, ToolbarSlot, useWorkspace, type ModelTab } from './Workspace'
import { ActionSummary, ThermalButton } from './modeling'
import { useModelText } from './modelText'
import type { ModelDraft } from './modelDraft'

const STYLE = { fire: 'var(--demand)', ambient: '#697991', adiabatic: '#36465a' }
const ICON: Record<Template, string> = {
  rect: 'M6 4h12v16H6z',
  slab: 'M3 9h18v6H3z',
  tee: 'M3 5h18v5h-7v9h-4v-9H3z',
  i_beam: 'M5 4h14v4h-5v8h5v4H5v-4h5V8H5z',
}


function Sample({ kind }: { kind: Exposure }) {
  return <span aria-hidden="true" className="model-sample" style={{ color: STYLE[kind], borderStyle: kind === 'adiabatic' ? 'dashed' : 'solid' }} />
}

/** Scale and screen mapping of an outline [mm] inside the drawing frame. */
function fit(o: number[], width: number, height: number, compact: boolean, complex: boolean, view: View) {
  let W = 0, H = 0
  for (let i = 0; i < o.length; i += 2) {
    W = Math.max(W, o[i])
    H = Math.max(H, o[i + 1])
  }
  const top = compact ? 60 : complex ? 60 : 80
  const bottom = compact && !complex ? 36 : 57
  const margin = compact ? 96 : 139
  // Reserve room for the tool strip when the width limits the fit.
  const strip = compact ? 54 : 62
  const scale = Math.min(Math.max(60, width - margin * 2 - strip) / W, (height - top - bottom) / H)
  const left = Math.max(margin + strip, (width - W * scale) / 2)
  const ox = width / 2 + view.x + (left - width / 2) * view.zoom
  const oy = height / 2 + view.y + (top - bottom - H * scale) * view.zoom / 2
  const r1 = (v: number) => Math.round(v * 10) / 10
  const pixels = scale * view.zoom
  return { height, width, scale: pixels, W, H, X: (x: number) => r1(ox + x * pixels), Y: (y: number) => r1(oy + (H - y) * pixels) }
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


export function SectionPanel({ cycle, drawing, openElement, bars, selected, select, state, setState, insp, wasmFailed, last, meshOn, setMeshOn, draft }: {
  cycle: CycleProps
  drawing?: React.RefObject<SVGSVGElement | null>
  openElement?: (id: string) => void
  bars: Bar[]
  selected?: string
  select: (id: string) => void
  state: BuilderState
  setState: (s: BuilderState) => void
  insp: Inspected | null
  wasmFailed: boolean
  last: Inspected | null
  meshOn: boolean
  setMeshOn: (on: boolean) => void
  draft?: ModelDraft
}) {
  const t = useT()
  const b = t.builder
  const { lang } = useLang()
  const text = useModelText()
  const { area, modelTab, setModelTab, compact, setInspectorOpen, setNavOpen, selectedBar, selectBar, problem } = useWorkspace()
  const [dimensions, showDimensions] = useState(true)
  const [boundary, showBoundary] = useState(true)
  const [reinforced, showReinforced] = useState(true)
  const [expanded, expand] = useState(false)
  const [brush, setBrush] = useState<Exposure>('fire')
  const [hover, setHover] = useState(-1)
  const [focus, setFocus] = useState<string | null>(null)
  const { template } = state
  const complex = template === 'tee' || template === 'i_beam'
  const section = modelTab === 'section'
  const editing = modelTab === 'reinforcement'
  const slab = template === 'slab'
  const faded = !!insp && insp.outline.length === 0
  const geom = insp && insp.outline.length > 0 ? insp : last
  const defaults = geom?.defaults ?? []
  const exposure = state.exposure ?? defaults
  const outline = useMemo(() => (geom ? drawOutline(template, geom.outline) : []), [geom, template])
  const frame = useRef<HTMLDivElement>(null)
  const visible = area === 'model' && modelTab !== 'fire'
  const { view, events, tools } = useCanvasNavigation(frame, visible, template)
  const [size, setSize] = useState({ width: 0, height: 0 })
  useEffect(() => {
    if (!frame.current) return
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect
      if (width && height) setSize({ width, height })
    })
    observer.observe(frame.current)
    return () => observer.disconnect()
  }, [visible])
  const scene = useMemo(() => outline.length && size.width ? fit(outline, size.width, size.height, compact, complex, view) : null,
    [outline, size, compact, complex, view])
  const lines = useMemo(() => scene ? dimLines(template, outline).map(l => {
    if (l.key === 'b') return { ...l, at: scene.H, offset: compact ? -30 : -40 }
    if (!l.offset) return l
    return { ...l, offset: Math.sign(l.offset) * (l.orient === 'v' ? compact ? 50 : complex ? 54 : 74 : 30) }
  }) : [], [scene, outline, template, compact, complex])
  const n = outline.length / 2
  const layout = state.mechanical?.reinforcement
  const rows = rowsOf(layout)
  const gfrpRows = new Set(rows.filter(x => x.row.material?.type === 'gfrp').map(x => x.id))
  const active = rows.find(x => x.id === selected)
  const width = Math.max(...outline.filter((_, i) => i % 2 === 0))
  const sx = template === 'slab' ? width / 1000 : 1
  const stirrup = layout?.stirrups
  const web = template === 'slab' ? 1000 : Number(state.dims.bw ?? state.dims.b)
  const height = Number(state.dims.h)
  const names = (template === 'i_beam' ? (n === 12 ? b.edgeNames.i12 : b.edgeNames.i8) : b.edgeNames[template]).split('|')
  const err = insp && !insp.ok ? translateError(insp.code, insp.params, t, template) : null
  // A blank field is "incomplete": the calculation stays blocked, but no error shows while it has focus.
  const blank = (key: string) => (key === 'duration' ? state.duration : (state.dims[key] ?? '')).trim() === ''
  const quiet = (key: string) => blank(key) && focus === key

  const bad = (key: string) => !!err?.fields.includes(key) && !quiet(key)
  const banner = err && (!err.fields.length || err.fields.some(bad)) ? err.message : undefined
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


  if (area !== 'model') return null

  const changeTab = (next: ModelTab) => {
    setModelTab(next)
    expand(false)
    if (next === 'reinforcement') showReinforced(true)
    if (next === 'section') showDimensions(true)
    setInspectorOpen(next !== 'fire' && (!compact || next !== 'reinforcement'))
  }
  const layers = [
    { label: b.cotas, on: dimensions, toggle: showDimensions },
    { label: text.exposure, on: boundary, toggle: showBoundary },
    ...(layout ? [{ label: t.editor.reinforcement, on: reinforced, toggle: showReinforced }] : []),
    { label: text.mesh, on: meshOn, toggle: setMeshOn },
  ]
  const nodeCount = insp?.ok ? insp.nodes.toLocaleString(lang) : '—'
  const meshToggle = <label className="model-check">
    <input type="checkbox" checked={meshOn} onChange={event => setMeshOn(event.target.checked)} />{b.meshToggle}
  </label>
  const edges = <div className="model-edges" style={{ gridTemplateRows: `repeat(${complex && !compact ? n / 2 : n}, auto)` }}>
    {Array.from({ length: n }, (_, i) => {
      const kind = exposure[i] ?? 'fire'
      return <button key={i} disabled={isLocked(template, i) || faded}
        aria-label={edgeText(i)} onClick={() => { showBoundary(true); doPaint(i) }}
        onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(-1)}
        onFocus={() => setHover(i)} onBlur={() => setHover(-1)}
        className={hv === i ? 'is-highlighted' : undefined}>
        <Sample kind={kind} /><span>{i + 1} · {names[i]}</span><span>{b.brushShort[kind]}</span>
      </button>
    })}
  </div>
  const field = (key: string, drawing = false) => {
    const duration = key === 'duration'
    const unit = duration ? 'min' : 'mm'
    const caption = duration ? text.duration : b.dims[key as keyof typeof b.dims]
    return <label className="model-label">
      {!drawing && (complex && !duration ? caption.replace(/ [bh]_\w+$/, '') : caption)}
      <span className={'model-number' + (focus === key ? ' is-linked' : '')}>
        <input aria-label={caption + ' [' + unit + ']'} type="number" inputMode={duration ? 'numeric' : 'decimal'}
          step={duration ? 1 : 'any'} min={duration ? 15 : undefined} max={duration ? typeof state.fire === 'object' ? 480 : 240 : undefined}
          value={duration ? state.duration : state.dims[key] ?? ''}
          onChange={event => setState(duration ? setDuration(state, event.target.value) : setDim(state, key, event.target.value))}
          aria-invalid={bad(key)} aria-describedby={bad(key) ? 'builder-banner' : undefined}
          onFocus={() => setFocus(key)} onBlur={() => setFocus(null)} />
        <span>{unit}</span>
      </span>
    </label>
  }
  const previous = problem && draft && insp?.ok ? draft : undefined
  const currentBar = editing && reinforced && !problem ? selectedBar : undefined
  const axis = active && scene && editing && reinforced && dimensions && (!problem || focus === 'axis')
  const a = active && Number.isFinite(active.row.a_mm) ? active.row.a_mm : 0
  const axisY = active && scene ? scene.Y(active.face === 'bottom' ? a : scene.H - a) : 0
  const faceY = scene ? scene.Y(active?.face === 'bottom' ? 0 : scene.H) : 0
  const selectOnDrawing = (bar: Bar) => {
    expand(false)
    select(bar.row)
    selectBar(bar)
    openElement?.(bar.row)
    if (!compact) setInspectorOpen(true)
  }

  const toolbar = <ToolbarSlot>
      <Segmented<ModelTab> sliding label={t.editor.model} value={modelTab} onChange={changeTab}
        options={(['section', 'reinforcement', 'materials', 'actions', 'fire'] as const).map(value =>
          ({ value, label: value === 'fire' ? (lang === 'es' ? 'Incendio' : 'Fire') : value === 'section' ? t.section : t.editor[value] }))} />
    </ToolbarSlot>
  if (modelTab === 'fire') return <>{toolbar}<FireEditor {...cycle} state={state} edit={setState} error={banner} /></>
  return <>
    {toolbar}
    <SidebarSlot>
      <div className="model-side">
        <h3>{t.shell.layers}</h3>
        {layers.map(({ label, on, toggle }) => <label key={label} className="model-check">
          <input type="checkbox" checked={on} onChange={event => toggle(event.target.checked)} />{label}
        </label>)}
        <section className="model-summary">
          <h3>{t.section}</h3>
          <dl>
            {!slab && <div><dt>{text.width}</dt><dd>{scene && !faded ? scene.W + ' mm' : '—'}</dd></div>}
            <div><dt>{text.height}</dt><dd>{state.dims.h ? state.dims.h + ' mm' : '—'}</dd></div>
            <div><dt>{text.nodes}</dt><dd>{nodeCount}</dd></div>
          </dl>
        </section>
        <ActionSummary actions={state.mechanical?.actions} slab={slab} sidebar />
        <section>
          <h3>{t.hypTitle}</h3><p>{t.spallingShort}</p>
          <details><summary className="model-link">{t.shell.details}</summary><p>{t.hyp.replace('{fire}', fireName(state.fire)).replace('{h}', String(cycle.r?.metadata.exposed_h_w_m2_k ?? '—'))}</p>
            <strong>{t.spallingTitle}</strong><p>{t.spallingLong}</p>
          </details>
        </section>
      </div>
    </SidebarSlot>
    {section && <Inspector>
      <div className="model-panel model-section">
        <h2>{b.templateGroup}</h2>
        <div className="model-templates" role="group" aria-label={b.templateGroup}>
          {TEMPLATES.map(k => <button key={k} type="button" aria-pressed={template === k} aria-label={b.templates[k]}
            onClick={() => { setHover(-1); setState(switchTemplate(state, k)) }}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true"><path d={ICON[k]} /></svg>
            {k === 'rect' ? 'Rect.' : b.templates[k]}
          </button>)}
        </div>
        <hr />
        <div className="model-columns">
          {DIM_KEYS[template].map(key => <div key={key}>{field(key)}</div>)}
        </div>
        <button className="model-link" onClick={() => changeTab('fire')}>{t.fireCurve} · {fireName(state.fire)} ↗</button>
        {field('duration')}
        {banner && <p className="model-error">{banner}</p>}
        <hr />
        <section>
          <div className="model-line"><h3>{text.exposure}</h3>
            <button type="button" className="model-link" disabled={!geom || faded}
              onClick={() => { showBoundary(true); setState(paintAll(state, defaults, brush)) }}>{b.applyAll}</button>
          </div>
          <p>{text.brush}</p>
          <div className="model-brush" role="group" aria-label={b.brushGroup}>
            {EXPOSURES.map(kind => <button key={kind} type="button" aria-pressed={brush === kind}
              onClick={() => { setBrush(kind); showBoundary(true) }}>
              <Sample kind={kind} />{b.brushes[kind]}{brush === kind && <Icon name="check" size={16} />}
            </button>)}
          </div>
        </section>
        <hr />
        {(!complex || compact) && n > 0 && <section><h4>{b.edgesTitle}</h4>{edges}</section>}
        {(complex || compact) && <div className="model-summary">
          {meshToggle}<dl><div><dt>{text.nodes}</dt><dd>{nodeCount}</dd></div></dl>
        </div>}
        <footer><ThermalButton disabled={!insp?.ok} /></footer>
      </div>
    </Inspector>}

    <div className={'model-canvas drawing-surface' + (expanded ? ' is-large' : '')} ref={frame} {...events}>
      {scene && geom ? <>
        <svg ref={drawing} role="group" aria-label={b.drawing} width={scene.width} height={scene.height}>
          <g opacity={faded ? .35 : 1}>
            <path data-section-outline="" d={pathOf(outline, scene)} fill="#e4ebf6" stroke="#697991" strokeWidth={2} />
            {mesh && <path d={mesh} stroke="#768bad" strokeOpacity={.6} strokeWidth={.55} fill="none" />}
            {slab && <path d={zigzag(outline, scene)} fill="none" stroke="#334155" strokeWidth={1.5} />}
            {boundary && Array.from({ length: n }, (_, i) => {
              const [x1, y1, x2, y2] = seg(outline, scene, i)
              const kind = exposure[i] ?? 'fire'
              const locked = isLocked(template, i) || faded
              return <g key={i}>
                <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={STYLE[kind]}
                  strokeWidth={hv === i ? 6 : 4} strokeDasharray={kind === 'adiabatic' ? '7 5' : undefined} />
                <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="transparent" strokeWidth={compact ? 30 : 18}
                  cursor={locked ? 'default' : 'pointer'} onClick={() => !locked && doPaint(i)}
                  onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(-1)}><title>{edgeText(i)}</title></line>
                {hv === i && <g transform={`translate(${(x1+x2)/2},${(y1+y2)/2})`} pointerEvents="none">
                  <rect x={-15} y={-13} width={30} height={26} rx={7} fill="white" stroke="var(--focus)" strokeWidth={2}/>
                  <text fill="var(--focus)" textAnchor="middle" y={5}>{i + 1}</text>
                </g>}
              </g>
            })}
            <g opacity={previous ? .48 : 1}>
              {reinforced && (!problem || previous) && stirrup && !faded && insp?.ok && Number.isFinite(stirrup.legs) && (() => {
                const a = stirrup.cover_mm + stirrup.diameter_mm / 2
                const span = (web - 2 * a) * sx
                if (!(span > 0 && height > 2 * a && a > 0 && stirrup.legs >= 2 && stirrup.legs * stirrup.diameter_mm < web)) return null
                const x = scene.X((width - span) / 2), y = scene.Y(height - a)
                const w = scene.X((width + span) / 2) - x, h = scene.Y(a) - y
                // Once the pitch falls below a pixel, draw at pixel resolution.
                const legs = Math.min(stirrup.legs, Math.max(2, Math.ceil(w) + 1))
                return <g stroke={stirrup.material?.type === 'gfrp' ? '#00796b' : '#64748b'} fill="none" strokeWidth={2} role="button" tabIndex={0}
                  aria-label={t.editor.stirrups} className="model-bar" onClick={() => openElement?.('links')}
                  onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openElement?.('links') } }}>
                  <rect x={x} y={y} width={w} height={h} rx={5} stroke="transparent" strokeWidth={12} />
                  <rect x={x} y={y} width={w} height={h} rx={5} />
                  {Array.from({ length: legs - 2 }, (_, k) => {
                    const xx = x + w * (k + 1) / (legs - 1)
                    return <line key={k} x1={xx} x2={xx} y1={y} y2={y+h} />
                  })}
                </g>
              })()}

              {reinforced && (previous?.bars ?? bars).map(bar => {
                const r = Math.max(4, scene.scale * bar.diameter / 2)
                const x = scene.X(bar.x * sx), y = scene.Y(bar.y)
                const accent = editing && !previous && bar.row === selected
                const label = barLabel(bar, t.editor)
                const ring = currentBar?.key === bar.key
                return <g key={bar.key} transform={`translate(${x},${y})`}>
                  <circle r={r} fill={accent ? 'var(--selection)' : gfrpRows.has(bar.row) ? '#00796b' : '#334155'} stroke="white" strokeWidth={1} />
                  {ring && <circle r={r + 3} fill="none" stroke="var(--selection)" strokeWidth={2} />}
                  {!previous && <circle r={Math.max(r, compact ? 15 : 10)} fill="transparent" role="button" tabIndex={0}
                    aria-label={label} aria-pressed={ring} className="model-bar" onClick={() => selectOnDrawing(bar)}
                    onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectOnDrawing(bar) } }}>
                    <title>{label}</title>
                  </circle>}
                </g>
              })}
            </g>
          </g>
          <g opacity={faded ? .35 : 1} fill="none" pointerEvents="none" stroke="#697991" strokeWidth={1}>
            {dimensions && lines.filter(l => !l.noLine).map(l => <path key={l.key} d={dimPath(l, scene)} />)}
            {axis && <path d={`M${scene.X(scene.W)} ${axisY}h18V${faceY}h-18`} />}
          </g>
        </svg>
        {currentBar && <button type="button" onClick={() => selectOnDrawing(currentBar)} className="model-bar-label" style={{
          top: compact ? '54%' : Math.max(124, Math.min(scene.height - 98,
            scene.Y(currentBar.y) + (currentBar.face === 'bottom' ? -80 : 80))) }}>
          <strong>{t.editor[currentBar.face]} {currentBar.layer + 1} · {t.editor.bar} {currentBar.index + 1}</strong>
          <span>({+currentBar.x.toFixed(2)}, {+currentBar.y.toFixed(2)}) mm{!compact && ' · Ø' + currentBar.diameter}</span>
        </button>}
        {previous && reinforced && <div className="model-bar-label">
          <span>{text.last}</span><strong>{previous.row.n} × Ø{previous.row.diameter_mm}</strong>
        </div>}
        {dimensions && lines.map(l => {
          const [cx, cy] = dimCenter(l, scene)
          return <div key={l.key} className="model-anchor" style={{ left: cx, top: cy }}>
            {field(l.key, true)}
            {l.noLine && <span className="model-no-web">{b.noWeb}</span>}
          </div>
        })}
        {axis && active && <div className="model-anchor model-axis" style={{
          left: Math.min(scene.width - 48, scene.X(scene.W) + 70),
          top: Math.min(scene.height - 28, Math.max(28, (axisY + faceY) / 2)) }}>
          <label className="model-number">a
            <input aria-label={t.editor.axis + ' [mm]'} type="number" step="any" inputMode="decimal"
              onFocus={() => setFocus('axis')} onBlur={() => setFocus(null)}
              value={Number.isFinite(active.row.a_mm) ? active.row.a_mm : ''}
              onChange={event => {
                const a_mm = event.currentTarget.valueAsNumber
                const rows = layout![active.face]!.map(row => row === active.row ? { ...row, a_mm } : row)
                setState({ ...state, mechanical: { ...state.mechanical, reinforcement: { ...layout, [active.face]: rows } } })
              }} />mm
          </label>
        </div>}
      </> : <div role={wasmFailed ? 'alert' : 'status'} className="model-loading">{wasmFailed ? b.loadError : b.loading}</div>}
      {scene && tools}
      {!compact && <div className="model-caption">
        <h2>{text.shape[template]}</h2>
        {scene && !faded && <p>{!slab && scene.W + ' × '}{scene.H} mm</p>}
      </div>}
      {!compact && boundary && !complex && <div className="model-legend">
        {EXPOSURES.filter(kind => exposure.includes(kind)).map(kind =>
          <span key={kind}><Sample kind={kind} />{b.brushes[kind]}</span>)}
      </div>}
      {compact && <button className="icon-button model-layers" aria-label={t.shell.layers} onClick={() => setNavOpen(true)}><Icon name="layers" /></button>}
      {!compact && (modelTab === 'materials' || meshOn) && <div className="model-mesh">
        {meshToggle}<p>{fmt(b.nodes, { n: nodeCount })}{!slab && ' · T3'}</p>
      </div>}
      <button className="icon-button model-expand" aria-label={expanded ? text.compact : t.shell.expand}
        title={expanded ? text.compact : t.shell.expand} aria-pressed={expanded} onClick={() => expand(!expanded)}>
        <Icon name={expanded ? 'close' : 'expand'} />
      </button>
    </div>
    {banner && <div role="alert" id="builder-banner" className="model-banner model-error">{banner}</div>}
    {state.notice && <div role="status" className="model-banner">{b.notice}</div>}
    {slab && <p className="model-banner">{bars.length ? t.editor.slab : b.slabNote}</p>}
    {section && complex && !compact && !expanded && <section className="model-bottom model-boundaries">
      <div className="model-line"><h2>{text.edges}</h2>{!active && <p>{text.emptyShort}</p>}</div>
      {edges}
    </section>}
  </>
}
