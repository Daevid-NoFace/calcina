import type { ThermalMetadata } from './types'
import { useLang } from './i18n'

/** One shared horizontal scale for the analytical events and the sampled histories. */
export function FirePlot({
  meta,
  values,
  end,
  minute,
  seek,
  unit,
  label,
  demand,
  failure,
}: {
  meta: ThermalMetadata
  values?: (number | null)[]
  end: number
  minute: number
  seek: (minute: number) => void
  unit: string
  label: string
  demand?: number
  failure?: number
}) {
  const { lang } = useLang()
  const a = meta.annex_a
  const points: [number, number | null][] = (values ?? meta.gas_c).slice(0, end + 1).map((v, i) => [i, v])
  if (!values && a) {
    if (a.peak_min <= end) points.push([a.peak_min, a.peak_c])
    if (a.cooling_end_min <= end) points.push([a.cooling_end_min, 20])
    points.sort(([x], [y]) => x - y)
  }
  const numbers = points.flatMap(([, v]) => (v == null ? [] : [v]))
  if (demand != null) numbers.push(demand)
  const low = values && numbers.length ? Math.min(...numbers) : 0
  const span = Math.max(0.1, Math.max(low, ...numbers) - low)
  const x = (t: number) => (1000 * t) / end
  const y = (v: number) => 150 - (135 * (v - low)) / span
  const color = values ? '#066ac7' : '#dc590b'
  const path = points
    .map(([t, v], i) => (v == null ? '' : (points[i - 1]?.[1] == null ? 'M' : 'L') + x(t) + ' ' + y(v)))
    .join('')
  const v = (values ?? meta.gas_c)[minute]
  const peak = Math.min(end, a?.peak_min ?? end)
  const cool = Math.min(end, a?.cooling_end_min ?? end)
  return (
    <div
      className="fire-plot"
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={end}
      aria-valuenow={Math.min(minute, end)}
      aria-valuetext={minute + ' min · ' + (v ?? '—') + ' ' + unit}
      onClick={(e) => {
        const box = e.currentTarget.getBoundingClientRect()
        seek(Math.round((end * (e.clientX - box.left)) / box.width))
      }}
      onKeyDown={(e) => {
        if (e.ctrlKey || e.metaKey || e.altKey) return
        const moves: Record<string, number> = {
          ArrowLeft: minute - 1,
          ArrowDown: minute - 1,
          ArrowRight: minute + 1,
          ArrowUp: minute + 1,
          Home: 0,
          End: end,
        }
        if (!(e.key in moves)) return
        e.preventDefault()
        seek(Math.max(0, Math.min(Math.floor(end), moves[e.key])))
      }}
    >
      <b>{unit}</b>
      <svg viewBox="0 0 1000 165" preserveAspectRatio="none" aria-hidden="true">
        <rect width={x(peak)} height="165" fill="#fff3e7" />
        <rect x={x(peak)} width={x(cool - peak)} height="165" fill="#dceeff" />
        {[15, 82.5, 150].map((h) => (
          <path key={h} d={'M0 ' + h + 'H1000'} stroke="#d4dfeb" />
        ))}
        {demand != null && (
          <path d={'M0 ' + y(demand) + 'H1000'} stroke="#c2410c" strokeDasharray="7 4" strokeWidth="2" />
        )}
        <path d={path} fill="none" stroke={color} strokeWidth="2.5" vectorEffect="non-scaling-stroke" />
        <path d={'M' + x(minute) + ' 0V165'} stroke="#52617b" strokeDasharray="4 3" vectorEffect="non-scaling-stroke" />
      </svg>
      {[0, 0.5, 1].map((f) => (
        <span key={f} style={{ top: y(low + span * f) / 1.65 + '%' }}>
          {(low + span * f).toLocaleString(lang, { maximumFractionDigits: 2 })}
        </span>
      ))}
      {[0, 1, 2, 3, 4].map((i) => (
        <small key={i} style={{ left: i * 25 + '%' }}>
          {+((end * i) / 4).toFixed(2)}
        </small>
      ))}
      {v != null && <i style={{ left: x(minute) / 10 + '%', top: y(v) / 1.65 + '%', background: color }} />}
      {failure != null && failure <= end && demand != null && (
        <i className="fire-cross" style={{ left: x(failure) / 10 + '%', top: y(demand) / 1.65 + '%' }} />
      )}
    </div>
  )
}
