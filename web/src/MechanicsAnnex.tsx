import { useT } from './i18n'
import { equilibrium, step, truss } from './mechanicsData'
import { SectionGraphic } from './ReportInspector'
import { input, legSamples, outcomeMessage, type Format, type ReportRow, type Trace } from './reportData'
import type { Check } from './resistance'
import type { Bar } from './reinforcement'
import type { SolverResult } from './types'

type Props = {
  annex: 'D' | 'E'
  trace?: Trace | null
  rows: ReportRow[]
  check: Check
  minute: number
  r: SolverResult
  bars: Bar[]
  fmt: Format
}

const blue = '#2459b3',
  amber = '#b45309',
  teal = '#007872',
  grid = '#b6c6d9'
type Balance = NonNullable<ReturnType<typeof equilibrium>>

function BalancePlot({
  data,
  height,
  unit,
  fmt,
}: {
  data: Balance
  height: number
  unit: string
  fmt: Format
}) {
  const d = useT().report
  const { face, axis, limit, concrete, steel, levels } = data
  const y = (v: number) => 12 + 218 * (1 - v / height)
  const strains = [...steel, { ...concrete, y: face }].sort((a, b) => a.y - b.y)
  const forces = [concrete, ...levels]
  const far = steel.reduce((a, b) => (a.arm > b.arm ? a : b), steel[0])
  const maxE = Math.max(...strains.map((b) => Math.abs(b.strain)))
  const maxS = Math.max(1, ...steel.map((b) => Math.abs(b.stress)))
  const maxF = Math.max(1, ...forces.map((b) => Math.abs(b.force)))
  const ex = (v: number) => 70 + (60 * v) / maxE
  return (
    <svg viewBox="0 0 496 280" role="img" aria-label={d.diagram}>
      {[d.strain, d.stress, d.forces].map((label, i) => (
        <g key={label} transform={`translate(${70 + i * 154} 0)`}>
          <line y1="12" y2="230" stroke={grid} />
          <text y="252" textAnchor="middle" fontSize="13" fontWeight="600">
            {label}
          </text>
          <text y="271" textAnchor="middle" fontSize="12" fill="#465e7e">
            {['ε · ‰', 'σ · MPa', 'ΣF · ' + unit][i]}
          </text>
        </g>
      ))}
      <line x2="456" y1={y(axis)} y2={y(axis)} stroke={amber} strokeDasharray="5 4" />
      <g stroke="#64748b">
        <line x1="459" x2="459" y1={y(face)} y2={y(far.y)} />
        <line x1="450" x2="468" y1={y(face)} y2={y(face)} />
        {forces.map((b, i) => (
          <line key={i} x1="453" x2="465" y1={y(b.y)} y2={y(b.y)} stroke={b.force < 0 ? amber : teal} />
        ))}
      </g>
      <text transform="translate(482 121) rotate(-90)" textAnchor="middle" fontSize="12" fill="#465e7e">
        {d.maxArm} · {fmt(far.arm * 1000, 1)} mm
      </text>
      <polyline
        points={strains.map((b) => ex(b.strain) + ',' + y(b.y)).join(' ')}
        fill="none"
        stroke={blue}
        strokeWidth="2"
      />
      <rect
        x="224"
        y={y(Math.max(face, limit))}
        height={Math.abs(y(face) - y(limit))}
        width={(60 * concrete.stress) / Math.max(maxS, concrete.stress)}
        fill={blue}
      />
      {steel.map((b, i) => {
        const x = 224 + (60 * b.stress) / Math.max(maxS, concrete.stress)
        return (
          <g key={i} transform={`translate(0 ${y(b.y)})`} fill={blue}>
            <circle cx={ex(b.strain)} r="3" />
            <line x1="224" x2={x} stroke={blue} strokeWidth="2" />
            <circle cx={x} r="3" />
          </g>
        )
      })}
      {forces.map((b, i) => {
        const dx = (62 * b.force) / maxF
        const color = dx < 0 ? amber : teal
        const head = Math.min(Math.abs(dx), 7)
        return (
          <g key={i} transform={`translate(378 ${y(b.y)}) scale(${dx < 0 ? -1 : 1} 1)`}>
            <line x2={Math.abs(dx)} stroke={color} strokeWidth="2.5" />
            <path d={`M${Math.abs(dx)} 0l-${head} -4v8Z`} fill={color} />
          </g>
        )
      })}
    </svg>
  )
}

function TrussPlot({
  data,
  fmt,
  reverse,
}: {
  data: NonNullable<ReturnType<typeof truss>>
  fmt: Format
  reverse: boolean
}) {
  const d = useT().report
  const { theta, z, pitch, count, rise } = data
  const end = pitch * count
  const top = 92 - rise / 2
  return (
    <svg viewBox="0 0 440 192" role="img" aria-label={d.concept}>
      <text x="18" y="18" fill={blue} fontSize="14" fontWeight="600">
        {d.struts}
      </text>
      <g transform={`translate(18 ${top + (reverse ? rise : 0)}) scale(1 ${reverse ? -1 : 1})`}>
        {Array.from({ length: count }, (_, i) => (
          <line
            key={i}
            x1={pitch * i}
            y1={rise}
            x2={pitch * (i + 1)}
            y2={0}
            stroke="#76a4e5"
            strokeWidth="9"
          />
        ))}
        {Array.from({ length: count + 1 }, (_, i) => (
          <line key={i} x1={pitch * i} x2={pitch * i} y2={rise} stroke={amber} strokeWidth="3" />
        ))}
        <path d={`M0 0H${end} M0 ${rise}H${end}`} stroke="#172e4a" strokeWidth="5" />
        <path d={`M${end + 16} 0v${rise}m-5 0h10m0 -${rise}h-10`} stroke="#465e7e" />
        <path
          d={`M32 ${rise}A32 32 0 0 0 ${32 * Math.cos((theta * Math.PI) / 180)} ${rise - 32 * Math.sin((theta * Math.PI) / 180)}`}
          stroke={amber}
          fill="none"
        />
      </g>
      <text x={end + 44} y="97" fontSize="13">
        z = {fmt(z * 1000, 1)}
      </text>
      <text x={end + 44} y="114" fontSize="12">
        mm
      </text>
      <text x="18" y="178" fill={amber} fontSize="14" fontWeight="600">
        {d.ties}
      </text>
      <text x="336" y="178" textAnchor="end" fontSize="14">
        θ = {fmt(theta, 1)}°
      </text>
    </svg>
  )
}

function Values({ items }: { items: [string, string][] }) {
  return (
    <dl className="specs">
      {items.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function MechanicsAnnex({ annex, trace, rows, check, minute, r, bars, fmt }: Props) {
  const t = useT(),
    d = t.report
  if (!trace || trace.minute !== minute)
    return <p role="status">{trace === null ? d.unavailable : t.computing}</p>
  const mm = (v?: number) => (v == null ? '—' : fmt(v * 1000, 1) + ' mm')
  const unit = rows.find((row) => row.method === 'shear')!.unit
  const force = (v?: number | null) => (v == null ? '—' : fmt(v / 1000) + ' ' + unit)
  if (annex === 'D')
    return (
      <>
        {rows.map(({ method, direction, key, capacity, unit: momentUnit }) => {
          if (method === 'shear' || !direction) return null
          const f = trace[method]?.find((f) => f.bending === direction)
          const data = f && equilibrium(f, bars.length)
          const get = (q: string) => f && step(f.steps, q)?.value
          const area = get('retained_concrete_area')
          const offsets = f?.steps.filter((s) => s.quantity === 'zone_applied_setback') ?? []
          return (
            <div key={key} id={'detail-' + key} className="mechanics-case">
              <h3>
                {method === 'zones' ? 'B.2' : 'B.1'} · {t.results[method]} · {t.results[direction]}
              </h3>
              <div className={data ? 'mechanics-figures balance-figures' : 'mechanics-figures'}>
                <SectionGraphic r={r} bars={bars} flex={f} />
                {data ? (
                  <BalancePlot
                    data={data}
                    fmt={fmt}
                    height={Math.max(...Array.from(r.outline).filter((_, i) => i % 2))}
                    unit={unit}
                  />
                ) : (
                  <p className="notice">
                    {!f
                      ? d.unavailable
                      : f.resistance.status === 'indeterminate'
                        ? d.equilibrium
                        : f.resistance.status === 'calculated'
                          ? d.missingDiagram
                          : d.loss}
                  </p>
                )}
              </div>
              {data && <p>{d.diagram}</p>}
              <Values
                items={[
                  [d.area, area == null ? '—' : fmt(area * 1e6, 1) + ' mm²'],
                  [d.axis, mm(get('neutral_axis_depth'))],
                  [d.block, mm(get('compression_block_depth'))],
                  [d.force, force(get('concrete_force'))],
                  [d.arm + ' · C', mm(data?.concrete.arm)],
                  ['M (Rd,fi)', capacity == null ? t.results.unknown : fmt(capacity) + ' ' + momentUnit],
                ]}
              />
              {data && (
                <>
                  <div className="scroll-table">
                    <table>
                      <caption>{d.arms}</caption>
                      <thead>
                        <tr>
                          <th>{t.editor.bar}</th>
                          <th>y [mm]</th>
                          <th>ε [‰]</th>
                          <th>σ [MPa]</th>
                          <th>F [{unit}]</th>
                          <th>{d.arm} [mm]</th>
                        </tr>
                      </thead>
                      <tbody>
                        {[data.concrete, ...data.steel].map((b, i) => (
                          <tr key={i}>
                            <th>{i || 'C'}</th>
                            <td>{fmt(b.y * 1000, 1)}</td>
                            <td>{i ? fmt(b.strain * 1000, 3) : '—'}</td>
                            <td>{fmt(b.stress / 1e6)}</td>
                            <td>{fmt(b.force / 1000)}</td>
                            <td>{fmt(b.arm * 1000, 1)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                  <p>
                    {d.balance} · {fmt(get('force_residual'), 6)} {unit === 'kN' ? 'N' : 'N/m'}
                  </p>
                </>
              )}
              {method === 'zones' && (
                <p className="notice">
                  {d.compare}. {d.setbacks}{' '}
                  {offsets.map((s) => '#' + ((input(s, 'edge') ?? 0) + 1) + ' · ' + mm(s.value)).join(' / ')}
                </p>
              )}
            </div>
          )
        })}
      </>
    )
  const legs = legSamples(trace)
  const governing = check.shear.points[minute].governing
  return (
    <>
      {trace.shear.directions.map(({ bending, steps, outcome, resistance_n }) => {
        const data = truss(steps)
        const strut = step(steps, 'v_rd_max')
        const concrete = step(steps, 'v_rd_c')
        const ties = step(steps, 'v_rd_s')
        const spacing = input(ties, 'spacing_mm')
        const points = legs.filter((l) => l.bending === bending)
        const flex = trace.isotherm500.find((f) => f.bending === bending)
        const message = outcomeMessage(outcome, t)
        return (
          <div key={bending} id={'detail-' + bending} className="mechanics-case">
            <h3>
              {t.results[bending]} · EN 1992-1-2 · D.3 {governing === bending && ' · ' + d.governing}
            </h3>
            <div className="mechanics-figures">
              <SectionGraphic {...{ r, bars, flex }} legs={points} shear />
              {data ? (
                <TrussPlot data={data} fmt={fmt} reverse={bending === 'hogging'} />
              ) : (
                <p className="notice">{message || (outcome === 'concrete' ? d.none : d.noTruss)}</p>
              )}
            </div>
            {data && <p>{d.concept}</p>}
            {data && message && <p className="notice">{message}</p>}
            <Values
              items={[
                [d.effective, mm(step(steps, 'effective_depth')?.value)],
                ['V (Rd,c)', force(concrete?.value)],
                ...(data
                  ? ([
                      [d.web, mm(input(strut, 'web_width_m'))],
                      ['θ', fmt(data.theta, 1) + '°'],
                      [d.arm + ' z', mm(data.z)],
                      [d.spacing, spacing == null ? '—' : fmt(spacing, 1) + ' mm'],
                      ['V (Rd,s)', force(ties?.value)],
                      ['V (Rd,max)', force(strut?.value)],
                    ] as [string, string][])
                  : []),
                ['V (Rd,fi)', resistance_n == null ? t.results.unknown : force(resistance_n)],
                [
                  d.mechanism,
                  outcome === 'concrete' || outcome === 'strut' || outcome === 'stirrups'
                    ? d[outcome]
                    : t.results.unknown,
                ],
              ]}
            />
            {points.length > 0 && (
              <p>
                {d.control} ·{' '}
                {points.map((p) => 'P' + p.leg + ' = ' + fmt(p.temperature, 1) + ' °C').join(' · ')}
              </p>
            )}
            {input(concrete, 'zero_tension_width_m') === 0 && <p className="notice">{d.zeroWidth}</p>}
            {step(steps, 'tension_area_anchorage_assumed_unverified') && (
              <p className="notice">{d.anchorage}</p>
            )}
          </div>
        )
      })}
    </>
  )
}
