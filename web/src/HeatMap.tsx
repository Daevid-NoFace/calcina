import { zoneOutline } from './zoneOutline'
import { barLabel, type Bar } from './reinforcement'
import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { SLAB_BAND, edgeSegments, isSlab } from './edges'
import { colorOf, locate, rasterize, sampleAt, type Mesh } from './field'
import { isoLines, placeLabels } from './isotherms'
import { PIN_COLORS, stepCursor, type Pin } from './pins'
import { useT } from './i18n'
import type { SolverResult } from './types'

const MAX_W = 760
const MAX_H = 440

/** Canvas heat map + isotherm overlay + hover tooltip for one frame. */
export function HeatMap({ show500, setbacks, bars, onBar, r, minute, pins, onPin, maxW }: { show500: boolean; setbacks?: number[] | null; bars: Bar[]; onBar: (bar: Bar) => void; maxW: number; r: SolverResult; minute: number; pins: Pin[]; onPin: (x: number, y: number) => void }) {
  const t = useT()
  const { nodes, triangles, outline, exposure } = r
  const mesh = useMemo<Mesh>(() => ({ nodes, triangles }), [nodes, triangles])
  // Bounding box [mm] of the section (it starts at the origin).
  const [bMm, hMm] = useMemo(() => {
    let bx = 0, by = 0
    for (let k = 0; k < outline.length; k += 2) {
      bx = Math.max(bx, outline[k])
      by = Math.max(by, outline[k + 1])
    }
    return [Math.round(bx * 1e6) / 1e3, Math.round(by * 1e6) / 1e3]
  }, [outline])
  const n = nodes.length / 2
  const slab = useMemo(() => isSlab(r.input), [r.input])
  // The slab is a 1D field in y: its 10 mm strip is stretched in x to a band (exact for a 1D field).
  const wMm = slab ? (bars.length ? 1000 : SLAB_BAND * hMm) : bMm
  const frame = useMemo(() => r.frames.subarray(minute * n, (minute + 1) * n), [r.frames, minute, n])
  const outlineD = useMemo(
    () => Array.from(outline, (v, k) => (k === 0 ? `M${v}` : k % 2 === 0 ? `L${v}` : ` ${v}`)).join('') + 'Z',
    [outline],
  )
  const W = Math.round(Math.min(MAX_W, maxW, (MAX_H * wMm) / hMm))
  const H = Math.round((W * hMm) / wMm)
  const canvas = useRef<HTMLCanvasElement>(null)
  const [tip, setTip] = useState<{ px: number; py: number; temp: number; x: number; y: number } | null>(null)
  // Keyboard cursor [mm]; null until the map is first focused with the keyboard.
  const [cur, setCur] = useState<{ x: number; y: number } | null>(null)
  // True while the keyboard drives the cursor (marker + announcements); pointer moves and blur clear it.
  const [keyActive, setKeyActive] = useState(false)
  const helpId = useId()
  const [hoverBar, setHoverBar] = useState<string | null>(null)
  const samples = useMemo(() => bars.map(bar => {
    const temp = sampleAt(mesh, frame, bar.sampleX / 1000, bar.y / 1000)
    const rgb = colorOf(temp ?? 20)
    const color = `rgb(${rgb & 255},${(rgb >> 8) & 255},${(rgb >> 16) & 255})`
    return { bar, temp, color }
  }), [mesh, frame, bars])
  const active = samples.find(s => s.bar.key === hoverBar)
  const barX = (bar: Bar) => bar.x / (slab ? 1000 : bMm) * 100

  useEffect(() => {
    const c = canvas.current
    const ctx = c?.getContext('2d')
    if (!c || !ctx) return
    const dpr = window.devicePixelRatio || 1
    const pw = Math.round(W * dpr)
    const ph = Math.round(H * dpr)
    c.width = pw
    c.height = ph
    const img = ctx.createImageData(pw, ph)
    new Uint32Array(img.data.buffer).set(rasterize(mesh, frame, bMm / 1000, hMm / 1000, pw, ph))
    ctx.putImageData(img, 0, 0)
  }, [frame, mesh, bMm, hMm, W, H])

  const zonePath = useMemo(() => setbacks ? zoneOutline(outline, setbacks) : '', [outline, setbacks])
  const iso = useMemo(() => {
    const b = bMm / 1000
    const h = hMm / 1000
    const levels = isoLines(frame, mesh).filter(l => show500 || l.level !== 500)
    const labels = placeLabels(
      levels.flatMap((l) => l.lines),
      b,
      h,
      W / b,
      H / h,
      { avoid: pins.map((p) => [p.x / 1000, p.y / 1000]) },
    )
    const flat = levels.flatMap((l) => l.lines)
    return levels.map(({ level, lines }) => ({
      level,
      lines: lines.map((points) => ({
        d: points.map((v, k) => `${k === 0 ? 'M' : k % 2 === 0 ? 'L' : ' '}${v}`).join(''),
        label: labels[flat.indexOf(points)],
      })),
    }))
  }, [frame, mesh, bMm, hMm, W, H, pins, show500])

  /** Shows the tooltip for a point [mm]; the sample is null outside the mesh. */
  const showAt = (xMm: number, yMm: number) => {
    const temp = sampleAt(mesh, frame, xMm / 1000, yMm / 1000)
    const px = (xMm / bMm) * W
    const py = (1 - yMm / hMm) * H
    setTip(temp === null ? null : { px, py, temp, x: xMm, y: yMm })
  }

  const onMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const x = ((e.clientX - box.left) / box.width) * bMm
    const y = (1 - (e.clientY - box.top) / box.height) * hMm
    setKeyActive(false)
    showAt(x, y)
  }

  const round1 = (v: number) => Math.round(v * 10) / 10

  const onFocus = (e: React.FocusEvent<HTMLDivElement>) => {
    if (!e.currentTarget.matches(':focus-visible')) return
    const c = cur ?? { x: bMm / 2, y: hMm / 2 }
    setCur(c)
    setKeyActive(true)
    showAt(c.x, c.y)
  }

  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const next = stepCursor(cur ?? { x: bMm / 2, y: hMm / 2 }, e.key, e.shiftKey, bMm, hMm)
    if (next) {
      e.preventDefault()
      setCur(next)
      setKeyActive(true)
      showAt(next.x, next.y)
    } else if ((e.key === 'Enter' || e.key === ' ') && keyActive && cur) {
      e.preventDefault()
      const x = round1(cur.x)
      const y = round1(cur.y)
      if (locate(mesh, x / 1000, y / 1000)) onPin(x, y)
    }
  }

  const onClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const round = (v: number) => Math.round(v * 10) / 10
    const x = round(((e.clientX - box.left) / box.width) * bMm)
    const y = round((1 - (e.clientY - box.top) / box.height) * hMm)
    if (locate(mesh, x / 1000, y / 1000)) onPin(x, y)
  }

  const segs = edgeSegments(outline, exposure, W / (bMm / 1000), H / (hMm / 1000), H, 4).filter((s) => !(slab && s.exposure === 2)) // no marks on the slab's cut ends
  let liveText = ''
  if (keyActive && cur) {
    if (!tip) liveText = t.pinOutside
    else {
      const xPart = slab ? '' : `x = ${Math.round(tip.x)} mm, `
      liveText = `${Math.round(tip.temp)} °C, ${xPart}y = ${Math.round(tip.y)} mm`
    }
  }

  return (
    <div className="flex flex-col items-center gap-2">
      <span className="text-xs text-slate-600">{slab ? t.strip1d.replace('{h}', String(hMm)) : `b = ${bMm} mm`}</span>
      <div className="flex items-center gap-2">
        {!slab && <span className="text-xs text-slate-600 [writing-mode:vertical-rl] rotate-180">h = {hMm} mm</span>}
        <div
          role="application"
          tabIndex={0}
          aria-label={`${t.aria} · ${minute} min`}
          aria-describedby={helpId}
          className="relative focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-600"
          style={{ width: W, height: H }}
          onPointerMove={onMove}
          onPointerLeave={() => !keyActive && setTip(null)}
          onClick={onClick}
          onFocus={onFocus}
          onBlur={() => {
            setKeyActive(false)
            setTip(null)
          }}
          onKeyDown={onKeyDown}
        >
          <span id={helpId} className="sr-only">{t.mapKeys}</span>
          <canvas ref={canvas} className="block h-full w-full" />
          <svg
            viewBox={`0 0 ${bMm / 1000} ${hMm / 1000}`}
            preserveAspectRatio="none"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full overflow-visible"
          >
            <g transform={`translate(0 ${hMm / 1000}) scale(1 -1)`} fill="none">
              <path d={outlineD} stroke="#0f172a" strokeWidth={1.5} strokeLinejoin="miter" vectorEffect="non-scaling-stroke" />
              {iso.flatMap(({ level, lines }) =>
                lines.map(({ d }, k) => (
                  <path
                    key={`${level}-${k}`}
                    d={d}
                    stroke="#fff"
                    strokeOpacity={level === 500 ? 1 : 0.55}
                    strokeWidth={level === 500 ? 2 : 1}
                    strokeDasharray={level === 500 ? '6 4' : undefined}
                    vectorEffect="non-scaling-stroke"
                  />
                )),
              )}
              {zonePath && <path d={zonePath} stroke="#22d3ee" strokeWidth="2.5" vectorEffect="non-scaling-stroke" />}
            </g>
          </svg>
          <svg width={W} height={H} aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-visible">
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
          </svg>
          {samples.map(({ bar, color, temp }) => {
            const size = Math.max(9, bar.diameter * H / hMm)
            const tracked = pins.find(p => p.bar?.key === bar.key)
            return <button type="button" key={bar.key}
              className="absolute -translate-x-1/2 -translate-y-1/2 cursor-pointer rounded-full border-[1.5px] border-white focus-visible:outline-2 focus-visible:outline-white"
              style={{ left: barX(bar) + '%', top: (1 - bar.y / hMm) * 100 + '%', width: size, height: size,
                background: color, boxShadow: tracked ? `0 0 0 3px ${PIN_COLORS[tracked.color]}` : '0 0 0 1px #0f172a' }}
              aria-label={barLabel(bar, t.editor) + ' · ' + (temp == null ? '—' : Math.round(temp)) + ' °C'}
              aria-pressed={!!tracked} onPointerEnter={() => { setTip(null); setHoverBar(bar.key) }}
              onPointerLeave={() => setHoverBar(null)} onPointerMove={e => e.stopPropagation()}
              onFocus={e => { e.stopPropagation(); setHoverBar(bar.key) }}
              onBlur={() => setHoverBar(null)} onKeyDown={e => e.stopPropagation()}
              onClick={e => { e.stopPropagation(); onBar(bar) }} />
          })}
          {pins.filter(p => !p.bar).map((p) => (
            <span
              key={p.id}
              aria-hidden="true"
              className="pointer-events-none absolute flex size-[22px] -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-white text-[11px] font-bold text-white shadow-[0_0_0_1.5px_rgba(0,0,0,0.7)]"
              style={{ left: `${(p.x / bMm) * 100}%`, top: `${(1 - p.y / hMm) * 100}%`, background: PIN_COLORS[p.color] }}
            >{p.num}</span>
          ))}
          <svg width={W} height={H} aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-visible">
            {segs.map((s, k) =>
              s.exposure === 0
                ? <line key={k} x1={s.x1} y1={s.y1} x2={s.x2} y2={s.y2} stroke="#c2410c" strokeWidth={4} strokeLinecap="square" />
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
          <span className="sr-only" aria-live="polite">
            {liveText}
          </span>
          {tip && !active && (
            <div
              className="pointer-events-none absolute z-10 flex -translate-y-full flex-col gap-0.5 whitespace-nowrap rounded-lg bg-slate-900 px-2.5 py-2 text-xs text-white shadow-lg"
              style={{ left: tip.px + 12, top: tip.py - 8 }}
            >
              <span className="font-semibold">{Math.round(tip.temp)} °C</span>
              <span className="text-slate-300">
                {slab ? '' : `x = ${Math.round(tip.x)} mm · `}y = {Math.round(tip.y)} mm
              </span>
            </div>
          )}
        </div>
      </div>
      {bars.length > 0 && <div className="min-h-6 text-center text-xs font-medium text-slate-800" style={{ maxWidth: W }} aria-live="polite">
        {active && <span>{barLabel(active.bar, t.editor)} · {active.temp === null ? '—' : Math.round(active.temp)} °C</span>}
        {slab && <p>{t.editor.slab}</p>}
      </div>}
    </div>
  )
}
