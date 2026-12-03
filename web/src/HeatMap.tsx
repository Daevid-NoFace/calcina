import { useEffect, useMemo, useRef, useState } from 'react'
import { chainSegments, colorOf, sampleT3 } from './field'
import { useT } from './i18n'
import type { SolverResult } from './types'

const MAX_W = 760
const MAX_H = 440

/** Canvas heat map + isotherm overlay + hover tooltip for one frame. */
export function HeatMap({ r, minute }: { r: SolverResult; minute: number }) {
  const t = useT()
  const { b: bMm, h: hMm, faces } = r.input
  const { nx, ny } = r
  const n = (nx + 1) * (ny + 1)
  const frame = useMemo(() => r.frames.subarray(minute * n, (minute + 1) * n), [r.frames, minute, n])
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
    const px = new Uint32Array(img.data.buffer)
    const b = bMm / 1000
    const h = hMm / 1000
    for (let py = 0; py < ph; py++) {
      const y = h * (1 - (py + 0.5) / ph) // canvas y down -> mesh y up
      for (let pxl = 0; pxl < pw; pxl++) {
        px[py * pw + pxl] = colorOf(sampleT3(frame, nx, ny, b, h, ((pxl + 0.5) / pw) * b, y))
      }
    }
    ctx.putImageData(img, 0, 0)
  }, [frame, nx, ny, bMm, hMm, W, H])

  const isoPath = useMemo(() => {
    const a = r.isoOffsets[minute]
    const z = r.isoOffsets[minute + 1]
    return chainSegments(r.iso, a, z)
      .map((p) => p.map((v, i) => `${i === 0 ? 'M' : i % 2 === 0 ? 'L' : ' '}${v}`).join(''))
      .join('')
  }, [r.iso, r.isoOffsets, minute])

  const onMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const px = e.clientX - box.left
    const py = e.clientY - box.top
    const x = (px / box.width) * (bMm / 1000)
    const y = (1 - py / box.height) * (hMm / 1000)
    setTip({ px, py, temp: sampleT3(frame, nx, ny, bMm / 1000, hMm / 1000, x, y), x: x * 1000, y: y * 1000 })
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
          className="relative ring-1 ring-slate-900"
          style={{ width: W, height: H }}
          onPointerMove={onMove}
          onPointerLeave={() => setTip(null)}
        >
          <canvas ref={canvas} className="block h-full w-full" />
          <svg
            viewBox={`0 0 ${bMm / 1000} ${hMm / 1000}`}
            preserveAspectRatio="none"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full overflow-visible"
          >
            <g transform={`translate(0 ${hMm / 1000}) scale(1 -1)`}>
              <path d={isoPath} fill="none" stroke="#fff" strokeWidth="2" strokeDasharray="6 4" vectorEffect="non-scaling-stroke" />
            </g>
          </svg>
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
