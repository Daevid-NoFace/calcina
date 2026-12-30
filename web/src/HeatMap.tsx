import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { damageAt } from './damage'
import { zoneOutline } from './zoneOutline'
import { barLabel, type Bar } from './reinforcement'
import { edgeSegments, isSlab } from './edges'
import { COLORBAR_GRADIENT, T_MAX, T_MIN, locate, rasterize, sampleAt } from './field'
import { isoLines, placeLabels } from './isotherms'
import { PIN_COLORS, stepCursor, type Pin } from './pins'
import { useT } from './i18n'
import type { SolverResult } from './types'
import { Icon } from './Icon'
import { useWorkspace } from './Workspace'
import { bubble, fieldSize, fitField, initialLayers, placeReading, sampleFrame, type Layers, type Sample } from './thermal'
import { useThermalText } from './thermalText'
import type { Reading } from './ThermalInspector'

type FieldProps = {
  bars: Bar[]
  pins: Pin[]
  minute: number
  setbacks?: number[] | null
  onBar: (bar: Bar) => void
  onPin: (x: number, y: number) => void
}

/** Report annexes supply a print width and their own legend. */
export function HeatMap({ r, show500, maxW, ...props }: FieldProps & { r: SolverResult; show500: boolean; maxW: number }) {
  const t = useT()
  const slab = isSlab(r.input)
  const { bMm, wMm, hMm } = fieldSize(r.outline, slab, !!props.bars.length)
  const W = Math.max(1, Math.round(Math.min(760, maxW, 440 * wMm / hMm)))
  const H = Math.max(1, Math.round(W * hMm / wMm))
  const data = useMemo(() => sampleFrame(r, props.minute, props.bars), [r, props.minute, props.bars])
  return <div className="flex flex-col items-center gap-2 text-xs text-slate-600">
    <span>{slab ? t.strip1d.replace('{h}', String(hMm)) : `b = ${bMm} mm`}</span>
    <div className="flex items-center gap-2">
      {!slab && <span className="[writing-mode:vertical-rl] rotate-180">h = {hMm} mm</span>}
      <Field {...props} {...{ r, data, bMm, hMm, W, H, slab }} layers={{ ...initialLayers, iso: show500 }} print />
    </div>
    {!!props.bars.length && slab && <p>{t.editor.slab}</p>}
  </div>
}

type Selected = { bar?: Bar; point?: Pin; reading?: Reading; clear?: () => void }
type DrawingProps = FieldProps & Selected & {
  r: SolverResult | null
  outline: Float64Array
  slab: boolean
  data: Sample | null
  layers: Layers
  depth: string
  enlarged: boolean
  expand?: () => void
}

export function ThermalDrawing({ r, outline, slab, data, layers, depth, enlarged, expand, ...props }: DrawingProps) {
  const t = useT()
  const s = useThermalText()
  const { compact, setNavOpen } = useWorkspace()
  const area = useRef<HTMLElement>(null)
  const [{ width, height }, setBounds] = useState({ width: 0, height: 0 })
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setBounds(entry.contentRect))
    observer.observe(area.current!)
    return () => observer.disconnect()
  }, [])
  const { bMm, hMm, wMm } = fieldSize(outline, slab, !!props.bars.length)
  const { W, H, left, top } = fitField(width, height, compact, wMm, hMm)
  const title = slab ? t.strip1d.replace('{h}', s.mm(hMm)) : s.mm(bMm) + ' × ' + s.mm(hMm) + ' mm'
  const controls = enlarged ? t.shell.overview : t.shell.expand
  const tee = outline.length === 16 && !props.bars.length
  return <section ref={area} className="thermal-map drawing-surface" aria-label={t.map}>
    {left > 176 && !compact && <div className="thermal-caption">
      <h3>{tee ? s.tee : t.shell.drawing}</h3>
      <p>{tee ? s.unreinforced : title}</p>
    </div>}
    {width > 0 && height > 0 && <div className="thermal-bounds" style={{ left, top, width: W, height: H }}>
      {layers.dimensions && <>
        {!slab && <span className="thermal-dimension"><span>{s.mm(bMm)} mm</span></span>}
        <span className="thermal-dimension vertical"><span>{s.mm(hMm)} mm</span></span>
      </>}
      {r && data
        ? <Field {...props} {...{ r, slab, data, bMm, hMm, W, H, layers }} margin={left}
            footer={height - top - H} compact={compact} />
        : <Pending {...props} {...{ outline, bMm, hMm, slab, layers }} />}
    </div>}
    {r ? <>
      <div className="thermal-scale" title="Inferno · 20–1200 °C" style={{ background: COLORBAR_GRADIENT }}>
        <b>°C</b>
        {[T_MAX, 1000, 800, 600, 400, 200, T_MIN].map(v =>
          <span key={v} style={{ top: (T_MAX - v) / (T_MAX - T_MIN) * 100 + '%' }}>{v}</span>)}
      </div>
      {layers.iso && <div className="thermal-depth" data-narrow={left < 188} title={t.depthNote}>
        {!compact && <i className="thermal-dash" />}500 °C <strong>{depth}</strong>
      </div>}
      {props.setbacks === null && <span className="thermal-zone-note" role="status">{t.results.emptyZone}</span>}
      {compact && <button className="icon-button thermal-layers" aria-label={t.shell.layers}
        onClick={() => setNavOpen(true)}><Icon name="layers" /></button>}
      {expand && <button className="icon-button thermal-expand" aria-label={controls} title={controls}
        onClick={expand}><Icon name={enlarged ? 'overview' : 'expand'} /></button>}
    </> : <p role="status" className="thermal-waiting">{s.waiting}</p>}
  </section>
}

/** Only current geometry and locations are valid before the new solver frame arrives. */
function Pending({ outline, bMm, hMm, slab, layers, bars, pins, bar }: FieldProps & Selected & {
  outline: Float64Array; bMm: number; hMm: number; slab: boolean; layers: Layers
}) {
  const points = Array.from(outline, (v, i) => i % 2 ? hMm - v * 1000 : v * 1000).join(' ')
  return <>
    <svg viewBox={`0 0 ${bMm} ${hMm}`} width="100%" height="100%" preserveAspectRatio="none" aria-hidden="true">
      <polygon points={points} fill="var(--control)" stroke="var(--muted)" vectorEffect="non-scaling-stroke" />
    </svg>
    {layers.bars && bars.map(b => {
      const pin = layers.tracking && pins.find(p => p.bar?.key === b.key)
      return <i className="thermal-mark" key={b.key} style={{
        left: b.x / (slab ? 1000 : bMm) * 100 + '%', top: (1 - b.y / hMm) * 100 + '%',
        background: bar?.key === b.key ? 'var(--selection)' : 'var(--ink)',
        boxShadow: pin ? '0 0 0 3px ' + PIN_COLORS[pin.color] : undefined,
      }} />
    })}
    {layers.tracking && <Points {...{ pins, bMm, hMm }} />}
  </>
}

function Points({ pins, bMm, hMm }: { pins: Pin[]; bMm: number; hMm: number }) {
  return pins.filter(p => !p.bar).map(p => (
    <span key={p.id} aria-hidden="true" className="thermal-mark thermal-point"
      style={{ left: (p.x / bMm) * 100 + '%', top: (1 - p.y / hMm) * 100 + '%', background: PIN_COLORS[p.color] }}
    >{p.num}</span>
  ))
}

interface Cursor { x: number; y: number }

/** Canvas and overlays share one transform. Sample only the current minute. */
function Field({ r, minute, data, layers, pins, onBar, onPin, setbacks, W, H, bMm, hMm, slab,
  bar, reading, point, clear, margin = 0, footer = 0, compact, print }: FieldProps & Selected & {
  r: SolverResult; slab: boolean; data: Sample; layers: Layers; W: number; H: number; bMm: number; hMm: number
  margin?: number; footer?: number; compact?: boolean; print?: boolean
}) {
  const t = useT()
  const s = useThermalText()
  const { outline, exposure } = r
  const { frame, samples } = data
  const mesh = r
  const outlineD = useMemo(
    () => Array.from(outline, (v, k) => (k === 0 ? `M${v}` : k % 2 === 0 ? `L${v}` : ` ${v}`)).join('') + 'Z',
    [outline],
  )
  const canvas = useRef<HTMLCanvasElement>(null)
  const [tip, setTip] = useState<Cursor | null>(null)
  const [cur, setCur] = useState<Cursor | null>(null)
  const [keyActive, setKeyActive] = useState(false)
  const helpId = useId()
  const [hoverBar, setHoverBar] = useState<string | null>(null)
  const barPosition = (b: Bar) => ({ x: b.x / (slab ? 1000 : bMm) * W, y: (1 - b.y / hMm) * H })
  const pinPosition = (p: Cursor) => ({ x: p.x / bMm * W, y: (1 - p.y / hMm) * H })

  useEffect(() => {
    const c = canvas.current
    const ctx = c?.getContext('2d')
    if (!c || !ctx) return
    const dpr = window.devicePixelRatio || 1
    const pw = Math.max(1, Math.round(W * dpr))
    const ph = Math.max(1, Math.round(H * dpr))
    c.width = pw
    c.height = ph
    const img = ctx.createImageData(pw, ph)
    new Uint32Array(img.data.buffer).set(rasterize(mesh, frame, bMm / 1000, hMm / 1000, pw, ph))
    ctx.putImageData(img, 0, 0)
  }, [frame, mesh, bMm, hMm, W, H])

  const hatch = useId()
  const damage = useMemo(() => !print && r.metadata.annex_a && (layers.damage || layers.permanent)
    ? damageAt(r,minute) : null, [print,r,minute,layers.damage,layers.permanent])
  const zonePath = useMemo(() => setbacks ? zoneOutline(outline, setbacks) : '', [outline, setbacks])
  const iso = useMemo(() => {
    const b = bMm / 1000
    const h = hMm / 1000
    if (!layers.iso && !layers.others) return []
    const levels = isoLines(frame, mesh).filter(l => l.level === 500 ? layers.iso : layers.others)
    const labels = print ? placeLabels(
      levels.flatMap((l) => l.lines),
      b,
      h,
      W / b,
      H / h,
      { avoid: pins.map((p) => [p.x / 1000, p.y / 1000]) },
    ) : []
    const flat = levels.flatMap((l) => l.lines)
    return levels.map(({ level, lines }) => ({
      level,
      lines: lines.map((points) => ({
        d: points.map((v, k) => `${k === 0 ? 'M' : k % 2 === 0 ? 'L' : ' '}${v}`).join(''),
        label: labels[flat.indexOf(points)],
      })),
    }))
  }, [frame, mesh, bMm, hMm, W, H, pins, layers.iso, layers.others, print])


  function pointer(e: React.MouseEvent<HTMLDivElement>) {
    const box = e.currentTarget.getBoundingClientRect()
    return { x: (e.clientX - box.left) / box.width * bMm, y: (1 - (e.clientY - box.top) / box.height) * hMm }
  }
  function track(p: Cursor) {
    const x = Math.round(p.x * 10) / 10, y = Math.round(p.y * 10) / 10
    if (locate(mesh, x / 1000, y / 1000)) onPin(x, y)
  }
  const center = { x: bMm / 2, y: hMm / 2 }
  function move(p: Cursor) {
    setCur(p)
    setKeyActive(true)
    setTip(p)
  }
  function onKeyDown(e: React.KeyboardEvent<HTMLDivElement>) {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const next = stepCursor(cur ?? center, e.key, e.shiftKey, bMm, hMm)
    if (next) {
      e.preventDefault()
      move(next)
    } else if ((e.key === 'Enter' || e.key === ' ') && cur) {
      e.preventDefault()
      track(cur)
    } else if (e.key === 'Escape') {
      setTip(null)
      setKeyActive(false)
      clear?.()
    }
  }

  const segs = edgeSegments(outline, exposure, W / (bMm / 1000), H / (hMm / 1000), H, print ? 4 : 2)
    .filter(segment => !(slab && segment.exposure === 2))
  const visible = layers.bars ? samples : []
  const active = visible.find(item => item.bar.key === hoverBar)
  const temp = tip && sampleAt(mesh, frame, tip.x / 1000, tip.y / 1000)
  const coordinates = tip && (slab ? '' : 'x ' + s.mm(tip.x) + ' · ') + 'y ' + s.mm(tip.y)
  let info = reading
  let anchor = layers.bars && bar ? barPosition(bar) : layers.tracking && point ? pinPosition(point) : null
  if (active) {
    info = { name: s.barName(active.bar, 'full'), short: s.barName(active.bar), temperature: s.temp(active.temp), color: active.color, details: '' }
    anchor = barPosition(active.bar)
  } else if (tip && temp != null && coordinates) {
    info = { name: coordinates + ' mm', short: coordinates, temperature: s.temp(temp), color: 'var(--selection)', details: '' }
    anchor = pinPosition(tip)
  }
  const avoid = visible.map(v => barPosition(v.bar))
  if (layers.tracking) avoid.push(...pins.filter(p => !p.bar).map(pinPosition))
  const webRight = outline.length === 16 && point && !tip && !active
    ? Math.max(...Array.from(outline).filter((_, i) => i % 2 === 0 && outline[i + 1] === 0)) * W / (bMm / 1000)
    : undefined
  const pos = anchor && !compact ? placeReading(anchor, avoid, W, H, Math.max(0, margin - 96), webRight) : null
  const above = anchor && pos && pos.top + bubble.height < anchor.y
  const below = anchor && pos && pos.top > anchor.y
  return <div
    role="application" tabIndex={0} aria-label={`${t.aria} · ${minute} min`} aria-describedby={helpId}
    className="thermal-field" style={{ width: W, height: H }}
    onPointerMove={e => {
      if (compact || e.pointerType === 'touch') return
      setKeyActive(false)
      setTip(pointer(e))
    }}
    onPointerLeave={() => !keyActive && setTip(null)}
    onClick={e => { setTip(null); track(pointer(e)) }}
    onFocus={e => { if (e.currentTarget.matches(':focus-visible')) move(cur ?? center) }}
    onBlur={() => { setKeyActive(false); setTip(null) }}
    onKeyDown={onKeyDown}>
    <span id={helpId} className="sr-only">{t.mapKeys}</span>
    <canvas ref={canvas} className="block h-full w-full" />
    <svg
      viewBox={`0 0 ${bMm / 1000} ${hMm / 1000}`}
      preserveAspectRatio="none"
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 h-full w-full overflow-visible"
    >
      <g transform={`translate(0 ${hMm / 1000}) scale(1 -1)`} fill="none">
        <path d={outlineD} stroke="#0f172a" strokeWidth={print ? 1.5 : 0.6} strokeLinejoin="miter" vectorEffect="non-scaling-stroke" />
        {damage && layers.damage && <><defs>
          <pattern id={hatch} patternUnits="userSpaceOnUse" width={bMm*0.006/W} height={hMm*0.006/H}
            viewBox="0 0 6 6" preserveAspectRatio="none">
            <path d="M0 0L6 6" stroke="#101c33" strokeWidth="2" />
          </pattern>
        </defs><path data-damage="area" d={damage.area} fill={'url(#'+hatch+')'} /></>}
        {damage && layers.permanent && <path data-damage="outline" d={damage.outline} stroke="#00d9ee"
          strokeWidth="3" vectorEffect="non-scaling-stroke" />}
        {iso.flatMap(({ level, lines }) =>
          lines.map(({ d }, k) => (
            <path
              key={`${level}-${k}`}
              d={d}
              stroke="#fff"
              strokeOpacity={level === 500 ? 1 : 0.45}
              strokeWidth={level === 500 ? 2 : 0.8}
              strokeDasharray={level === 500 ? '6 4' : undefined}
              vectorEffect="non-scaling-stroke"
            />
          )),
        )}
        {zonePath && <path d={zonePath} stroke="#22d3ee" strokeWidth="2.5" vectorEffect="non-scaling-stroke" />}
      </g>
    </svg>
    {print && <svg width={W} height={H} aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-visible">
      {iso.flatMap(({ level, lines }) =>
        lines.map(({ label }, k) =>
          label && (
            <text
              key={`${level}-${k}`}
              x={(label[0] / (bMm / 1000)) * W}
              y={(1 - label[1] / (hMm / 1000)) * H}
              textAnchor="middle"
              dominantBaseline="central"
              fontSize="10"
              fontWeight={level === 500 ? 700 : 500}
              fill="#fff"
              stroke="rgba(0,0,0,0.75)"
              strokeWidth="3"
              paintOrder="stroke"
            >{level}</text>
          ),
        ),
      )}
    </svg>}
    <svg width={W} height={H} aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-visible">
      {segs.map((s, k) =>
        s.exposure === 0
          ? <line key={k} x1={s.x1} y1={s.y1} x2={s.x2} y2={s.y2} stroke="#c2410c" strokeWidth={print ? 4 : 2} strokeLinecap="square" />
          : <line key={k} x1={s.x1} y1={s.y1} x2={s.x2} y2={s.y2} stroke="#334155" strokeWidth={1.5} strokeDasharray="5 4" />,
      )}
    </svg>
    {keyActive && cur && (
      <span
        aria-hidden="true"
        className="pointer-events-none absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1.5px_rgba(0,0,0,0.7)]"
        style={{ left: (cur.x / bMm) * W, top: (1 - cur.y / hMm) * H }}
      />
    )}

    {visible.map(({ bar: b, temp, color }) => {
      const selected = b.key === bar?.key
      const tracked = layers.tracking && pins.find(p => p.bar?.key === b.key)
      const size = Math.max(selected ? 15 : 10, b.diameter * H / hMm)
      const pos = barPosition(b)
      return <button type="button" key={b.key} className="thermal-mark thermal-bar"
        style={{ left: pos.x, top: pos.y, width: size, height: size,
          background: selected ? 'var(--accent)' : tracked ? 'var(--ink)' : color,
          boxShadow: tracked ? `0 0 0 3px ${PIN_COLORS[tracked.color]}` : '0 0 0 1px var(--ink)' }}
        aria-label={barLabel(b, t.editor) + ' · ' + s.temp(temp)} aria-pressed={selected}
        onPointerEnter={e => { if (!compact && e.pointerType !== 'touch') { setTip(null); setHoverBar(b.key) } }}
        onPointerLeave={() => setHoverBar(null)} onPointerMove={e => e.stopPropagation()}
        onFocus={e => { e.stopPropagation(); if (e.currentTarget.matches(':focus-visible')) setHoverBar(b.key) }}
        onBlur={() => setHoverBar(null)} onKeyDown={e => { e.stopPropagation(); if (e.key === 'Escape') clear?.() }}
        onClick={e => { e.stopPropagation(); onBar(b) }} />
    })}
    {layers.tracking && <Points {...{ pins, bMm, hMm }} />}
    <span className="sr-only" aria-live="polite">
      {keyActive && (temp == null ? t.pinOutside : s.temp(temp) + ', ' + coordinates + ' mm')}
    </span>
    {anchor && info && (pos ?
      <div className="thermal-bubble" style={{ ...pos, ...bubble }}>
        {!above && !below && <svg className="absolute inset-0 overflow-visible" width={bubble.width} height={bubble.height} aria-hidden="true">
          <line x1={anchor.x > pos.left ? bubble.width : 0} x2={anchor.x - pos.left + (anchor.x > pos.left ? -12 : 12)}
            y1={anchor.y - pos.top} y2={anchor.y - pos.top} stroke="var(--cursor)" />
        </svg>}
        <span>{info.name}</span>
        <strong>{info.temperature}</strong>
        {(above || below) && <i style={{ left: Math.max(10, Math.min(bubble.width - 10, anchor.x - pos.left)), top: above ? '100%' : 0 }} />}
      </div>
      : <div className="thermal-inline" style={{ left: 16 - margin, bottom: 12 - footer }}>
          <i className="thermal-dot" style={{ background: info.color }} />{info.short}<strong>{info.temperature}</strong>
        </div>)}
  </div>
}
