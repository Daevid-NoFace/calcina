import { useEffect, useRef, useState, type ReactNode } from 'react'
import { setDuration, type BuilderState } from './builder'
import { useLang, useT } from './i18n'
import { Inspector } from './Workspace'
import { Timeline, usePlayback } from './Timeline'
import { fireName, type FireInput } from './projectV3'
import { crossing, governingSeries, histories, milestones, type Mechanical, type Series } from './fireHistory'
import { FirePlot } from './FirePlot'
import type { SolverResult } from './types'
import './fire.css'

export interface CycleProps {
  r: SolverResult | null
  check?: Mechanical | null
  minute: number
  seek: (minute: number) => void
}

const ranges = {
  o: [0.02, 0.2, 'O · m½'],
  b: [100, 2200, 'b · J/(m²·s½·K)'],
  q_td: [50, 1000, 'qₜ,ᵈ · MJ/m²'],
} as const

export function FireEditor({
  state,
  edit,
  error,
  ...cycle
}: CycleProps & {
  state: BuilderState
  edit: (state: BuilderState) => void
  error?: string
}) {
  const es = useLang().lang === 'es'
  const t = useT()
  const p = typeof state.fire === 'object' ? state.fire.parametric : undefined
  const max = p ? 480 : 240
  const play = usePlayback(!!cycle.r, cycle.minute, cycle.r?.minutes ?? 0, cycle.seek)
  const update = (patch: Partial<FireInput>) => {
    if (p) edit({ ...state, fire: { parametric: { ...p, ...patch } } })
  }
  const names = es
    ? { o: 'Aberturas', b: 'Inercia térmica', q_td: 'Carga de fuego' }
    : { o: 'Opening factor', b: 'Thermal inertia', q_td: 'Fire load' }
  const keys = Object.keys(ranges) as (keyof typeof ranges)[]
  const bad = keys.filter((k) => p && !(p[k] >= ranges[k][0] && p[k] <= ranges[k][1]))
  const duration = Number(state.duration)
  const invalid = !Number.isInteger(duration) || duration < 15 || duration > max
  return (
    <div className="fire-page">
      <Inspector>
        <div className="model-panel">
          <h2>{t.hypTitle}</h2>
          <p>{t.spallingLong}</p>
        </div>
      </Inspector>
      <Timeline {...play} disabled={!cycle.r} />
      <FireCycle {...cycle} seek={play.seek}>
        <div className="fire-fields">
          <label>
            {t.fireCurve}
            <select
              value={p ? 'parametric' : String(state.fire)}
              onChange={(e) => {
                const v = e.target.value
                edit({
                  ...state,
                  fire:
                    v === 'parametric'
                      ? { parametric: { o: 0.15, b: 1500, q_td: 100, growth: 'medium' } }
                      : v === 'iso834'
                        ? v
                        : 'astm_e119',
                })
              }}
            >
              <option value="iso834">ISO 834</option>
              <option value="astm_e119">ASTM E119</option>
              <option value="parametric">{es ? 'Paramétrico' : 'Parametric'} · EN 1991-1-2 A</option>
            </select>
          </label>
          {p &&
            keys.map((k) => {
              const [min, max, label] = ranges[k]
              return (
                <label key={k}>
                  {names[k]}
                  <span>{label}</span>
                  <input
                    type="number"
                    step="any"
                    min={min}
                    max={max}
                    inputMode="decimal"
                    aria-invalid={bad.includes(k)}
                    value={Number.isFinite(p[k]) ? p[k] : ''}
                    onChange={(e) => update({ [k]: e.target.valueAsNumber })}
                  />
                  <small>
                    {min} – {max}
                  </small>
                </label>
              )
            })}
          {p && (
            <label>
              {es ? 'Crecimiento' : 'Growth'}
              <select value={p.growth} onChange={(e) => update({ growth: e.target.value as FireInput['growth'] })}>
                <option value="slow">{es ? 'Lento' : 'Slow'}</option>
                <option value="medium">{es ? 'Medio' : 'Medium'}</option>
                <option value="fast">{es ? 'Rápido' : 'Fast'}</option>
              </select>
            </label>
          )}
          <label>
            {es ? 'Duración' : 'Duration'} · min
            <input
              type="number"
              min={15}
              max={max}
              step={1}
              value={state.duration}
              aria-invalid={invalid}
              onChange={(e) => edit(setDuration(state, e.target.value))}
            />
            <small>15 – {max}</small>
          </label>
        </div>
        {(error || invalid || bad.length > 0) && (
          <div role="alert" className="model-error">
            {invalid || bad.length
              ? es
                ? 'Revisa los intervalos indicados. La duración debe ser entera.'
                : 'Check the indicated ranges. Duration must be an integer.'
              : error}
          </div>
        )}
      </FireCycle>
      {cycle.r && (
        <p>{t.hyp.replace('{fire}', fireName(state.fire)).replace('{h}', String(cycle.r.metadata.exposed_h_w_m2_k))}</p>
      )}
    </div>
  )
}

export function FireCycle({
  r,
  check,
  minute,
  seek,
  children,
  resistance,
  map,
}: CycleProps & {
  children?: ReactNode
  resistance?: boolean
  map?: ReactNode
}) {
  const { lang } = useLang()
  const es = lang === 'es'
  const [selected, select] = useState<Series['id']>()
  const [full, setFull] = useState(false)
  const strip = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const list = strip.current
    const target = list?.querySelector<HTMLElement>('[aria-pressed=true]')
    if (list && target && list.scrollWidth > list.clientWidth) {
      list.scrollLeft +=
        target.getBoundingClientRect().left -
        list.getBoundingClientRect().left -
        (list.clientWidth - target.offsetWidth) / 2
    }
  }, [minute, check, selected, r])
  if (!r)
    return (
      <div className="fire-cycle">
        <div key="inputs">{children}</div>
      </div>
    )
  const meta = r.metadata,
    a = meta.annex_a
  const rows = check && a ? histories(check) : []
  const lead = governingSeries(rows)
  const row = (resistance && rows.find((x) => x.id === selected)) || lead || rows[0]
  const flex = check && ('flexure' in check ? check.flexure : check.isotherm500)
  const limits = flex?.parametric_limits
  const fmt = (v?: number | null, digits = 2) =>
    v == null ? '—' : v.toLocaleString(lang, { maximumFractionDigits: digits })
  const name = (s: Series) =>
    s.id === 'shear' ? (es ? 'Cortante' : 'Shear') : (es ? 'Flexión' : 'Bending') + (s.id === 'hogging' ? ' −' : ' +')
  const slab = JSON.parse(r.input).section.slab
  const unitFor = (series?: Series) => (series?.id === 'shear' ? 'kN' : 'kN·m') + (slab ? '/m' : '')
  const unit = unitFor(row)
  function verdict(s?: Series, global = false) {
    const f = global && check && 'times' in check ? check.times.first : s?.failure
    if (!f) return es ? 'Sin demanda comprobable' : 'No checkable demand'
    switch (f.status) {
      case 'indeterminate':
        return (es ? 'Indeterminado desde ' : 'Indeterminate from ') + f.first_unknown_min + ' min'
      case 'survived':
        return es ? 'Resiste el ciclo completo' : 'Survived the full fire'
      case 'fire_not_completed':
        return es ? 'Incendio no completado' : 'Fire not completed'
      default:
        return (
          (es ? 'Fallo · ' : 'Failure · ') +
          (global && s ? name(s) + ' · ' : '') +
          (f.status === 'failed_heating' ? (es ? 'calentamiento' : 'heating') : es ? 'enfriamiento' : 'cooling') +
          ' · ' +
          fmt(f.minute, 6) +
          ' min'
        )
    }
  }
  const labels = es
    ? {
        peak: 'Pico del gas',
        before: 'Antes del fallo',
        failure: 'Primer fallo',
        minimum: 'Mínimo',
        ambient: 'Gas a 20 °C',
        recovery: 'Sobre la demanda',
        end: 'Fin del cálculo',
      }
    : {
        peak: 'Gas peak',
        before: 'Before failure',
        failure: 'First failure',
        minimum: 'Minimum',
        ambient: 'Gas at 20 °C',
        recovery: 'Above demand',
        end: 'End of analysis',
      }
  const events = milestones(meta, lead ?? row)
  const end = a && !full && minute <= 60 ? Math.min(60, r.minutes) : r.minutes
  const plot = { meta, minute, seek, end }
  const capacity = row?.values[minute]
  const failure = lead && crossing(lead)
  const heating = es ? 'Calentamiento' : 'Heating',
    cooling = es ? 'Enfriamiento del gas' : 'Gas cooling'
  return (
    <div className="fire-cycle" data-resistance={resistance}>
      {resistance && (
        <>
          <div className="fire-verdict" data-failed={Number.isFinite(failure)} role="status">
            {verdict(lead, true)}
            {failure != null && isFinite(failure) && (
              <button
                onClick={() => {
                  select(undefined)
                  seek(Math.ceil(failure))
                }}
              >
                {es ? 'Ver minuto ' : 'View minute '}
                {Math.ceil(failure)} ↗
              </button>
            )}
          </div>
          {flex?.demand.status === 'slab_lateral_exposure' && (
            <strong role="alert">
              {es
                ? 'Flexión sin evaluar por exposición lateral de la losa.'
                : 'Bending unavailable for a slab with lateral exposure.'}
            </strong>
          )}
          {limits?.numerical_only && (
            <strong role="alert">
              {es ? 'Solo resultado numérico' : 'Numerical result only'} · EN 1992-1-2 B.1(b)
              {!limits.opening_ok && ' · O < 0.14 m½'}
              {limits.minimum_width_m == null
                ? ' · qₜ,ᵈ > 800 MJ/m²'
                : ' · b min = ' + fmt(limits.minimum_width_m * 1000) + ' mm'}
            </strong>
          )}
        </>
      )}
      {a && (
        <div className="fire-events" ref={strip}>
          {events.map(({ kind, time }) => (
            <button
              key={kind}
              aria-pressed={minute === Math.ceil(time)}
              data-event={kind}
              onClick={() => {
                if (kind !== 'peak' && kind !== 'ambient' && kind !== 'end') select(undefined)
                seek(Math.ceil(time))
              }}
              title={time + ' min'}
            >
              <b>{fmt(time)} min</b>
              {labels[kind]}
              <small>
                {!Number.isInteger(time)
                  ? '→ ' + Math.ceil(time) + ' min'
                  : kind === 'peak'
                    ? fmt(a.peak_c, 1) + ' °C'
                    : kind === 'minimum'
                      ? fmt((lead ?? row)?.values[time]) + ' ' + unitFor(lead ?? row)
                      : kind === 'recovery'
                        ? es
                          ? 'Persiste el fallo'
                          : 'Failure stands'
                        : ''}
              </small>
            </button>
          ))}
        </div>
      )}
      {children && <div key="inputs">{children}</div>}
      <div className={map ? 'fire-pair' : ''}>
        {map}
        {!(map && resistance) && (
          <div className="fire-card">
            <div className="fire-line">
              <h2>
                {resistance
                  ? row && name(row)
                  : map
                    ? es
                      ? 'Daño acumulado'
                      : 'Accumulated damage'
                    : es
                      ? 'Vista previa del incendio'
                      : 'Fire preview'}{' '}
                · {minute} min
                {a &&
                  map &&
                  ' · ' + (minute < a.peak_min ? heating : minute < a.cooling_end_min ? cooling : labels.ambient)}
              </h2>
              {a && r.minutes > 60 && (
                <button
                  onClick={() => {
                    if (end > 60 && minute > 60) seek(60)
                    setFull(end === 60)
                  }}
                >
                  0–{end === 60 ? r.minutes : 60} min
                </button>
              )}
            </div>
            {resistance && (
              <div className="fire-tabs">
                {rows.map((s) => (
                  <button key={s.id} aria-pressed={row === s} onClick={() => select(s.id)}>
                    {name(s)} · {verdict(s)}
                  </button>
                ))}
              </div>
            )}
            <div className="fire-line">
              <b>Gas · {fmt(meta.gas_c[minute], 1)} °C</b>
              {a && !resistance && !map && (
                <>
                  <span>
                    {labels.peak} · {fmt(a.peak_min)} min · {fmt(a.peak_c)} °C
                  </span>
                  <span>
                    {labels.ambient} · {fmt(a.cooling_end_min)} min
                  </span>
                </>
              )}
              {row && (resistance || map) && (
                <b>
                  {name(row)} · {fmt(capacity, 3)} {unit}
                </b>
              )}
              {resistance && row?.demand != null && (
                <span>
                  {es ? 'Demanda' : 'Demand'} · {fmt(row.demand, 3)} {unit} ·{' '}
                  {capacity == null ? '—' : capacity === 0 ? '∞' : fmt(100 * Math.abs(row.demand / capacity), 1)} %
                </span>
              )}
            </div>
            {map && (
              <p>
                {es
                  ? 'El rayado conserva las zonas que alcanzaron 500 °C. La línea discontinua sigue la temperatura actual.'
                  : 'Hatching retains areas that reached 500 °C. The dashed line follows the current temperature.'}
              </p>
            )}
            <FirePlot {...plot} label={es ? 'Temperatura del gas' : 'Gas temperature'} unit="°C" />
            {resistance && row && (
              <>
                <div className="fire-line">
                  <span>
                    <i className="fire-key" />
                    {name(row)}
                  </span>
                  {row.demand != null && (
                    <span>
                      <i className="fire-key demand" />
                      {es ? 'Demanda' : 'Demand'}
                    </span>
                  )}
                  {Number.isFinite(crossing(row)) && (
                    <span>
                      <i className="fire-key crossing" />
                      {labels.failure} · {fmt(crossing(row))} min
                    </span>
                  )}
                </div>
                <FirePlot {...plot} values={row.values} demand={row.demand} failure={crossing(row)} unit={unit} label={name(row)} />
              </>
            )}
            {a && (
              <div className="fire-line">
                <span>
                  <i className="fire-key heating" />
                  {heating}
                </span>
                <span>
                  <i className="fire-key cooling" />
                  {cooling}
                </span>
                <span>
                  {labels.ambient} · {fmt(a.cooling_end_min)} min
                </span>
              </div>
            )}
            {a && !resistance && !map && (
              <p>
                {a.regime === 'fuel_controlled'
                  ? es
                    ? 'Controlado por combustible'
                    : 'Fuel controlled'
                  : es
                    ? 'Controlado por ventilación'
                    : 'Ventilation controlled'}
              </p>
            )}
          </div>
        )}
      </div>
      {resistance && (
        <p>
          {es
            ? 'No se modela la pérdida adicional de resistencia del hormigón al enfriarse.'
            : 'Additional concrete strength loss during cooling is omitted.'}
          {check &&
            'isotherm500' in check &&
            (es
              ? ' Método de zonas no aplicable (EN 1992-1-2 §4.2.1).'
              : ' Zone method unavailable (EN 1992-1-2 §4.2.1).')}
        </p>
      )}
    </div>
  )
}
