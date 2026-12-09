import { useEffect, useMemo, useRef, useState } from 'react'
import { locate, rasterize, sampleAt, type Mesh } from './field'
import { isoLines, placeLabels } from './isotherms'
import { PIN_COLORS, type Pin } from './pins'
import { useT } from './i18n'
import type { SolverResult } from './types'

const MAX_W = 760
const MAX_H = 440

/** Canvas heat map + isotherm overlay + hover tooltip for one frame. */
export function HeatMap({ r, minute, pins, onPin }: { r: SolverResult; minute: number; pins: Pin[]; onPin: (x: number, y: number) => void }) {
  const t = useT()
  const { faces } = r.input
  const { nodes, triangles, outline } = r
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
  const frame = useMemo(() => r.frames.subarray(minute * n, (minute + 1) * n), [r.frames, minute, n])
  const outlineD = useMemo(
    () => Array.from(outline, (v, k) => (k === 0 ? `M${v}` : k % 2 === 0 ? `L${v}` : ` ${v}`)).join('') + 'Z',
    [outline],
  )
  const W = Math.round(Math.min(MAX_W, (MAX_H * bMm) / hMm))
  const H = Math.round((W * hMm) / bMm)
  const canvas = useRef<HTMLCanvasElement>(null)
  const [tip, setTip] = useState<{ px: number; py: number; temp: number; x: number; y: number } | null>(null)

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

  const iso = useMemo(() => {
    const b = bMm / 1000
    const h = hMm / 1000
    const levels = isoLines(frame, mesh)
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
  }, [frame, mesh, bMm, hMm, W, H, pins])

  const onMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const px = e.clientX - box.left
    const py = e.clientY - box.top
    const x = (px / box.width) * (bMm / 1000)
    const y = (1 - py / box.height) * (hMm / 1000)
    const temp = sampleAt(mesh, frame, x, y)
    setTip(temp === null ? null : { px, py, temp, x: x * 1000, y: y * 1000 })
  }

  const onClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const round = (v: number) => Math.round(v * 10) / 10
    const x = round(((e.clientX - box.left) / box.width) * bMm)
    const y = round((1 - (e.clientY - box.top) / box.height) * hMm)
    if (locate(mesh, x / 1000, y / 1000)) onPin(x, y)
  }

  const bar = 'absolute bg-fire'
  return (
    <div className="flex flex-col items-center gap-2">
      <span className="text-xs text-slate-600">b = {bMm} mm</span>
      <div className="flex items-center gap-2">
        <span className="text-xs text-slate-600 [writing-mode:vertical-rl] rotate-180">h = {hMm} mm</span>
        <div
          role="img"
          aria-label={`${t.aria} · ${minute} min`}
          className="relative"
          style={{ width: W, height: H }}
          onPointerMove={onMove}
          onPointerLeave={() => setTip(null)}
          onClick={onClick}
        >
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
          {pins.map((p) => (
            <span
              key={p.id}
              aria-hidden="true"
              className="pointer-events-none absolute flex size-[22px] -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-white text-[11px] font-bold text-white shadow-[0_0_0_1.5px_rgba(0,0,0,0.7)]"
              style={{ left: `${(p.x / bMm) * 100}%`, top: `${(1 - p.y / hMm) * 100}%`, background: PIN_COLORS[p.color] }}
            >{p.num}</span>
          ))}
          {/* ponytail: fire bars assume the rectangle form (one bar per face) until the M2.8 builder draws per-edge exposure. */}
          {faces.bottom && <div className={`${bar} inset-x-0 -bottom-1.5 h-1`} />}
          {faces.top && <div className={`${bar} inset-x-0 -top-1.5 h-1`} />}
          {faces.left && <div className={`${bar} inset-y-0 -left-1.5 w-1`} />}
          {faces.right && <div className={`${bar} inset-y-0 -right-1.5 w-1`} />}
          {tip && (
            <div
              className="pointer-events-none absolute z-10 flex -translate-y-full flex-col gap-0.5 whitespace-nowrap rounded-lg bg-slate-900 px-2.5 py-2 text-xs text-white shadow-lg"
              style={{ left: tip.px + 12, top: tip.py - 8 }}
            >
              <span className="font-semibold">{Math.round(tip.temp)} °C</span>
              <span className="text-slate-300">
                x = {Math.round(tip.x)} mm · y = {Math.round(tip.y)} mm
              </span>
            </div>
          )}
        </div>
      </div>
    </div>
  )
}
