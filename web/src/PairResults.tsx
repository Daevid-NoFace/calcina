import { useState } from 'react'
import { useLang } from './i18n'
import { ComparisonPlot } from './ComparisonPlot'
import { capacity, delta, demand, series, type Metric, type Pair } from './comparison'

export function PairResults({
  pair,
  minute,
  seek,
  models,
  slab,
}: {
  pair: Pair
  minute: number
  seek: (minute: number) => void
  models: boolean
  slab: boolean
}) {
  const es = useLang().lang === 'es'
  const [metric, setMetric] = useState<Metric>('sagging')
  const labels = es ? ['Flexión +', 'Flexión −', 'Cortante'] : ['Sagging', 'Hogging', 'Shear']
  const unit = (k: Metric) => (k === 'shear' ? 'kN' : 'kN·m') + (slab ? '/m' : '')
  const names = models ? ['Bisby', 'Saafi'] : ['A', 'B']
  const x = pair.differences.map((d) => d.minute)
  const variants = [pair.a, pair.b]
  const lines = variants.map((v, i) => ({ label: names[i], values: x.map((m) => capacity(v, metric, m)) }))
  const loads = variants.map((v) => demand(v, metric))
  const actions = loads.flatMap((v, i) =>
    v == null || (i && loads[0] === v)
      ? []
      : [
          {
            label: (loads[0] === loads[1] ? (es ? 'Acción' : 'Demand') : names[i]) + ' · ' + v,
            demand: true,
            values: x.map(() => v),
          },
        ],
  )
  const fmt = (v: number | null, signed = false, digits = 2) =>
    v == null ? '—' : (signed && v > 0 ? '+' : '') + v.toFixed(digits)
  const table = (minutes: number[], keys: readonly Metric[]) => (
    <table>
      <thead>
        <tr>
          <th>min</th>
          <th>{es ? 'Esfuerzo' : 'Check'}</th>
          <th>{names[0]}</th>
          <th>{names[1]}</th>
          <th>Δ</th>
        </tr>
      </thead>
      <tbody>
        {minutes.flatMap((m) =>
          keys.map((k) => (
            <tr key={m + k} onClick={() => seek(m)}>
              <td>
                <button className="model-link" onClick={() => seek(m)}>
                  {m}
                </button>
              </td>
              <td>
                {labels[series.indexOf(k)]} ({unit(k)})
              </td>
              {variants.map((v, i) => (
                <td key={i}>{fmt(capacity(v, k, m), false, k === 'shear' ? 4 : 2)}</td>
              ))}
              <td>{fmt(delta(pair, k, m), true, k === 'shear' ? 4 : 2)}</td>
            </tr>
          )),
        )}
      </tbody>
    </table>
  )
  const rows = [
    ['minute', 'check', 'unit', names[0], names[1], 'delta', 'demand_a', 'demand_b', 'failure_delta_min'],
    ...x.flatMap((m) =>
      series.map((k) => [
        m,
        k,
        unit(k),
        capacity(pair.a, k, m),
        capacity(pair.b, k, m),
        delta(pair, k, m),
        demand(pair.a, k),
        demand(pair.b, k),
        pair.failure_delta_min,
      ]),
    ),
  ]
  return (
    <div className="compare-grid">
      <div>
        <select
          className="lab-field"
          aria-label={es ? 'Esfuerzo' : 'Check'}
          value={metric}
          onChange={(e) => setMetric(e.target.value as Metric)}
        >
          {series.map((k, i) => (
            <option key={k} value={k}>
              {labels[i]} ({unit(k)})
            </option>
          ))}
        </select>
        <p className="compare-current">
          {minute} min · {names[0]} {fmt(lines[0].values[minute])} · {names[1]} {fmt(lines[1].values[minute])} · Δ{' '}
          {fmt(delta(pair, metric, minute), true, metric === 'shear' ? 4 : 2)}
        </p>
        <ComparisonPlot
          title={labels[series.indexOf(metric)] + ' (' + unit(metric) + ')'}
          axis={es ? 'Tiempo [min]' : 'Time [min]'}
          x={x}
          lines={[...lines, ...actions]}
          selected={minute}
          select={seek}
          rows={rows}
        />
      </div>
      <div>
        <h3>{es ? 'Diferencia del primer fallo' : 'First failure difference'}</h3>
        {pair.failure_delta_min != null ? (
          <strong className="compare-delta">{fmt(pair.failure_delta_min, true)} min</strong>
        ) : (
          <p>
            {es
              ? 'Se necesitan acciones iguales y dos fallos conocidos.'
              : 'Requires matching demands and two known failures.'}
          </p>
        )}
        <h3>
          {minute} min · Δ = {names[1]} − {names[0]}
        </h3>
        <div className="compare-scroll">{table([minute], series)}</div>
        {variants.map(
          (v, i) =>
            v.shear_error && (
              <p role="alert" key={i}>
                {names[i]} · {es ? 'Cortante sin evaluar. Falta f_fb.' : 'Shear unavailable. Missing f_fb.'}
              </p>
            ),
        )}
        <details>
          <summary>{es ? 'Ver todas las diferencias' : 'View all differences'}</summary>
          <div className="compare-scroll">{table(x, [metric])}</div>
        </details>
      </div>
    </div>
  )
}
