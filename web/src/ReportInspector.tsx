import { fireName } from './projectV3'
import { useT } from './i18n'
import { Icon } from './Icon'
import type { Bar } from './reinforcement'
import type { Direction } from './resistance'
import { legSamples, type FlexureTrace, input, type Format, type ReportRow, type Trace } from './reportData'
import type { SolverResult } from './types'
import { isSlab } from './edges'

export function ReportInspector({
  governing,
  jump,
  annexes,
  rows,
  selected,
  select,
  trace,
  r,
  bars,
  minute,
  fmt,
}: {
  governing?: Direction | null
  jump: (id: string) => void
  annexes: string[]
  rows: ReportRow[]
  selected?: ReportRow
  select: (key: string) => void
  trace?: Trace | null
  r: SolverResult
  bars: Bar[]
  minute: number
  fmt: Format
}) {
  const t = useT(),
    d = t.report
  const flex =
    selected && selected.method !== 'shear'
      ? trace?.[selected.method]?.find((f) => f.bending === selected.direction)
      : selected?.method === 'shear'
        ? trace?.isotherm500.find((f) => f.bending === governing)
        : undefined
  const value = (name: string) => flex?.steps.find((s) => s.quantity === name)?.value
  const neutral = flex?.steps.find((s) => s.quantity === 'neutral_axis_depth')
  const { w, height, slab } = sectionSize(r)
  const legs =
    selected?.method === 'shear' && trace ? legSamples(trace).filter((l) => l.bending === governing) : []
  const annex = selected?.method === 'shear' ? 'E' : 'D'
  const mm = (v?: number) => (v == null ? '—' : fmt(v * 1000, 1) + ' mm')
  const force = (v?: number) => (v == null ? '—' : fmt(v / 1000) + (slab ? ' kN/m' : ' kN'))
  const item = (label: string, v: string) => (
    <div key={label}>
      <dt>{label}</dt>
      <dd>{v}</dd>
    </div>
  )
  return (
    <div className="review-detail">
      {selected && (
        <select
          className="lab-field"
          aria-label={t.results.method}
          value={selected.key}
          onChange={(e) => select(e.target.value)}
        >
          {rows.map((row) => (
            <option key={row.key} value={row.key}>
              {t.results[row.method]} {row.direction ? t.results[row.direction] : ''}
            </option>
          ))}
        </select>
      )}
      <figure>
        <SectionGraphic {...{ r, bars, flex, legs }} shear={selected?.method === 'shear'} />
        <figcaption>
          {flex?.retained_contours_m ? t.results.layers : t.section} · {fmt(w * 1000, 0)} ×{' '}
          {fmt(height * 1000, 0)} mm
        </figcaption>
      </figure>
      <dl className="specs">
        {!selected && (
          <>
            {item(t.gas.replace('{fire}', fireName(r.metadata.fire)), fmt(r.metadata.gas_c[minute], 1) + ' °C')}
            {item(d.nodes, String(r.metadata.node_count))}
          </>
        )}
        {flex && selected?.method !== 'shear' && (
          <>
            {item(t.results.flexure, t.results[flex.bending])}
            {item(d.axis, mm(neutral?.value))}
            {item(d.block, mm(value('compression_block_depth')))}
            {item(d.force, force(value('concrete_force')))}
          </>
        )}
        {selected?.method === 'shear' &&
          trace?.shear.directions.map(({ bending, steps }) => {
            const strut = steps.find((s) => s.quantity === 'v_rd_max')
            const theta = input(strut, 'theta_deg')
            return (
              <div key={bending}>
                <dt>{t.results[bending]}</dt>
                <dd>
                  z = {mm(input(strut, 'z_m'))} · θ = {theta == null ? '—' : fmt(theta, 1) + '°'}
                </dd>
              </div>
            )
          })}
        {selected &&
          item(
            selected.method === 'shear' ? 'V (Rd,fi)' : 'M (Rd,fi)',
            selected.capacity == null ? t.results.unknown : fmt(selected.capacity) + ' ' + selected.unit,
          )}
      </dl>
      {selected && !trace && <p role="status">{trace === null ? d.unavailable : t.computing}</p>}
      {selected && annexes.includes(annex) && (
        <button
          className="lab-button mt-3 w-full"
          onClick={() =>
            jump(
              'detail-' +
                (selected.method === 'shear'
                  ? (governing ?? trace?.shear.directions[0]?.bending)
                  : selected.key),
            )
          }
          disabled={!trace}
        >
          <Icon name="back" size={16} />{d.jump} {annex}
        </button>
      )}
    </div>
  )
}

function sectionSize(r: SolverResult) {
  const outline = Array.from(r.outline)
  const width = Math.max(...outline.filter((_, i) => !(i % 2)))
  const height = Math.max(...outline.filter((_, i) => i % 2))
  const slab = isSlab(r.input)
  const w = slab ? 1 : width
  const points = Array.from(r.exposure, (_, i) => [(r.outline[i * 2] * w) / width, r.outline[i * 2 + 1]])
  const line = Math.max(w, height) / 160

  return { w, height, points, line, slab }
}

export function SectionGraphic({
  r,
  bars,
  flex,
  legs = [],
  shear = false,
}: {
  r: SolverResult
  bars: Bar[]
  flex?: FlexureTrace
  legs?: ReturnType<typeof legSamples>
  shear?: boolean
}) {
  const t = useT()
  const { w, height, points, line } = sectionSize(r)
  const neutral = flex?.steps.find((s) => s.quantity === 'neutral_axis_depth')
  const face = input(neutral, 'compression_y_m')
  const y =
    face != null && neutral ? face + (flex?.bending === 'sagging' ? -1 : 1) * neutral.value : undefined
  return (
    <svg
      viewBox={`0 0 ${w} ${height}`}
      role="img"
      aria-label={legs.length ? t.report.control : flex?.retained_contours_m ? t.results.layers : t.section}
    >
      <g transform={`translate(0 ${height}) scale(1 -1)`} strokeWidth={line}>
        <polygon points={points.join(' ')} fill="#f1f5f9" stroke="#64748b" />
        {points.map(
          ([x, y], i) =>
            r.exposure[i] === 0 && (
              <line
                key={i}
                x1={x}
                y1={y}
                x2={points[(i + 1) % points.length][0]}
                y2={points[(i + 1) % points.length][1]}
                stroke="#ea580c"
                strokeWidth={line * 1.6}
              />
            ),
        )}
        {[flex?.retained_contours_m, shear ? null : flex?.compression_contours_m].map(
          (contours, i) =>
            contours && (
              <path
                key={i}
                d={contours.map((c) => 'M' + c.join(' ') + 'Z').join(' ')}
                fill={i ? '#4175cd' : '#dbeafe'}
                stroke="#1d4ed8"
                fillRule="evenodd"
              />
            ),
        )}
        {!shear && y != null && (
          <line x1={0} x2={w} y1={y} y2={y} stroke="#c2410c" strokeDasharray={line * 4} />
        )}
        {bars.map((bar) => (
          <circle
            key={bar.key}
            cx={bar.x / 1000}
            cy={bar.y / 1000}
            r={bar.diameter / 2000}
            stroke="white"
            fill="#172e4a"
          />
        ))}
        {legs.map(
          (l) =>
            l.x != null &&
            l.y != null && (
              <g key={l.leg}>
                <circle cx={l.x} cy={l.y} r={line * 3.5} fill="#b45309" stroke="white" />
                <text
                  transform={`translate(${l.x} ${l.y}) scale(1 -1)`}
                  x={l.x < w / 2 ? line * 5 : -line * 5}
                  y={line * 3}
                  textAnchor={l.x < w / 2 ? 'start' : 'end'}
                  fontSize={line * 9}
                  fontWeight="bold"
                  fill="#92400e"
                  stroke="white"
                  paintOrder="stroke"
                >
                  P{l.leg}
                </text>
              </g>
            ),
        )}
      </g>
    </svg>
  )
}
