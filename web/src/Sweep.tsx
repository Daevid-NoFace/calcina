import {studyKey,type Kind,type Study} from './studies'
import { useEffect, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { solverProject, type BuilderState } from './builder'
import { rowsOf } from './reinforcement'
import { ComparisonPlot } from './ComparisonPlot'
import {
  modeLabel,
  promote,
  sweepValues,
  timeLabel,
  type Compare,
  type Parameter,
  type Sample,
  type Target,
} from './comparison'

type Props = { capture:(kind:Kind,study:Study)=>void; restored?:Study; source:'A'|'B'; base: BuilderState; compare: Compare; replace: (b: BuilderState) => void; active: boolean }
const units = { a_mm: 'mm', diameter_mm: 'mm', n: '', f_fu_mpa: 'MPa', f_ck_mpa: 'MPa' }

export function Sweep({ capture,restored,source,base, compare, replace, active }: Props) {
  const es = useLang().lang === 'es'
  const t = useT().editor
  const [parameter, setParameter] = useState<Parameter>(restored?.config.target?.parameter??'a_mm')
  const [rowId, setRow] = useState(()=>rowsOf(base.mechanical?.reinforcement).find(x=>x.face===restored?.config.target?.face&&x.i===restored?.config.target?.row)?.id??'')
  const [interval, setInterval] = useState(!restored)
  const [input, setInput] = useState(restored?.config.values?.join(' ')??'20 80 5')
  const [samples, setSamples] = useState<Sample[]>(restored?.samples??[])
  const [running, run] = useState(false)
  const [error, setError] = useState('')
  const [index, select] = useState(0)
  const rows = rowsOf(base.mechanical?.reinforcement).filter(
    (x) => parameter !== 'f_fu_mpa' || x.row.material?.type === 'gfrp',
  )
  const row = rows.find((x) => x.id === rowId) ?? rows[0]
  const target: Target = parameter === 'f_ck_mpa' ? { parameter } : { parameter, face: row?.face, row: row?.i }
  const values = sweepValues(input, interval)
  const json = solverProject(base)
  const key = JSON.stringify([source,json, target, values])
  const [last, setLast] = useState(key)
  if (key !== last) {
    setLast(key)
    setSamples([])
    select(0)
    setError('')
    run(false)
  }
  if (!active && running) run(false)
  const count = samples.length
  const done = count === values.length
  const request = JSON.stringify({ kind: 'sweep', ...target, values: values.slice(count, count + 4) })
  useEffect(() => {
    if (!active || !running || done || key !== last) return
    let cancelled = false
    compare(json, request)
      .then((text) => {
        if (cancelled) return
        const part: Sample[] = JSON.parse(text)
        setSamples((prev) => [...prev, ...part])
        if (count + part.length >= values.length) run(false)
      })
      .catch((e) => {
        if (!cancelled) {
          setError(String(e))
          run(false)
        }
      })
    return () => {
      cancelled = true
    }
  }, [active, running, done, compare, json, request, key, last, count, values.length])
  const published = useRef(restored?.samples)
  const settings = JSON.stringify({base:source,target,values,count})
  useEffect(()=>{
    if(!active||!count||key!==last||published.current===samples)return
    published.current=samples
    const config: Study['config'] = JSON.parse(settings)
    capture('sweep',{config,key:studyKey('sweep',config,json,json),samples})
  },[active,count,key,last,json,capture,samples,settings])
  const selected = samples[index]
  const failures = samples.map((s) => s.times?.first)
  const invalid = samples.filter((s) => s.error).length
  const unknown = failures.filter((f) => f?.status === 'indeterminate').length
  const observed = failures.flatMap((f) => (f?.status === 'failed' ? [f.minute] : []))
  const names = {
    a_mm: t.a_mm,
    diameter_mm: t.diameter_mm,
    n: t.n,
    f_fu_mpa: 'GFRP · f_fu [MPa]',
    f_ck_mpa: t.f_ck_mpa,
  }
  if (!active || key !== last) return null
  return (
    <div className="compare-sweep">
      <div className="compare-tools">
        <select
          className="lab-field"
          aria-label={es ? 'Parámetro' : 'Parameter'}
          value={parameter}
          onChange={(e) => {
            const next = e.target.value as Parameter
            setParameter(next)
            setInput(
              { a_mm: '20 80 5', diameter_mm: '8 32 2', n: '1 10 1', f_fu_mpa: '500 1200 50', f_ck_mpa: '25 50 5' }[
                next
              ],
            )
            setInterval(true)
          }}
        >
          {Object.entries(names).map(([v, label]) => (
            <option key={v} value={v}>
              {label}
            </option>
          ))}
        </select>
        {parameter !== 'f_ck_mpa' && (
          <select
            className="lab-field"
            aria-label={t.row}
            value={row?.id ?? ''}
            onChange={(e) => setRow(e.target.value)}
          >
            {!row && <option>—</option>}
            {rows.map((x) => (
              <option key={x.id} value={x.id}>
                {t[x.face]} {x.i + 1}
              </option>
            ))}
          </select>
        )}
        <select
          className="lab-field"
          aria-label={es ? 'Entrada' : 'Input'}
          value={Number(interval)}
          onChange={(e) => setInterval(e.target.value === '1')}
        >
          <option value="1">{es ? 'Intervalo' : 'Interval'}</option>
          <option value="0">{es ? 'Lista' : 'List'}</option>
        </select>
        <label className="model-label">
          {interval ? (es ? 'Inicio, fin, paso' : 'Start, end, step') : es ? 'Valores' : 'Values'}
          <input className="lab-field" value={input} onChange={(e) => setInput(e.target.value)} />
        </label>
        <button
          className="lab-button lab-primary"
          disabled={(!row && parameter !== 'f_ck_mpa') || !values.length}
          onClick={() => {
            if (done) {
              setSamples([])
              select(0)
            }
            setError('')
            run(!running)
          }}
        >
          {running
            ? es
              ? 'Cancelar'
              : 'Cancel'
            : count && !done
              ? es
                ? 'Reanudar'
                : 'Resume'
              : es
                ? 'Ejecutar barrido'
                : 'Run sweep'}
        </button>
      </div>
      <p>
        {count} / {values.length} {es ? 'muestras' : 'samples'} · {values.slice(0, 12).join(', ')}
        {values.length > 12 ? ' … ' + values.at(-1) : ''} {units[parameter]}
      </p>
      {!values.length && (
        <p role="alert">
          {es ? 'Revisa los valores. Máximo 10 000 muestras.' : 'Check values. Maximum 10,000 samples.'}
        </p>
      )}
      {values.length > 12 && (
        <details>
          <summary>{es ? 'Ver valores' : 'View values'}</summary>
          <p>{values.join(', ')}</p>
        </details>
      )}
      {parameter === 'f_fu_mpa' && !row && (
        <p role="alert">{es ? 'Falta una fila GFRP.' : 'A GFRP row is required.'}</p>
      )}
      {error && <p role="alert">{error}</p>}
      {!!count && (
        <>
          <progress value={count} max={values.length} />
          <p>
            {es ? 'Válidas' : 'Valid'} {count - invalid - unknown} · {es ? 'Inválidas' : 'Invalid'} {invalid} ·{' '}
            {es ? 'Indeterminadas' : 'Indeterminate'} {unknown}
            {!done && (es ? ' · Incompleto' : ' · Incomplete')}
          </p>
          <div className="compare-grid">
            <div>
              <ComparisonPlot
                title={(es ? 'Primer fallo' : 'First failure') + ' [min]'}
                axis={names[parameter]}
                x={samples.map((s) => s.value)}
                selected={index}
                select={select}
                survived={failures.map((f) => f?.status === 'survived')}
                lines={[
                  {
                    label: 't [min]',
                    values: failures.map((f) =>
                      f?.status === 'failed' ? f.minute : f?.status === 'survived' ? f.through_min : null,
                    ),
                  },
                ]}
                rows={[
                  [parameter, 'status', 'failure_min', 'through_min', 'governing', 'error'],
                  ...samples.map(({ value, times, error }) => {
                    const f = times?.first
                    return [
                      value,
                      error ? 'invalid' : (f?.status ?? 'no_demand'),
                      f?.status === 'failed' ? f.minute : null,
                      f?.status === 'survived' ? f.through_min : null,
                      times?.governing,
                      error,
                    ]
                  }),
                ]}
              />
              <p>▲ {es ? 'Sin fallo durante el incendio' : 'Survived the fire'}</p>
              {!!observed.length && (
                <p>
                  {es ? 'Último fallo observado' : 'Latest observed failure'} · {Math.max(...observed).toFixed(2)} min
                </p>
              )}
            </div>
            <div>
              <strong>
                {selected.value} {units[parameter]} · {selected.error ?? timeLabel(selected.times!.first, es)}
              </strong>
              <p>
                <button
                  className="lab-button"
                  disabled={!!selected.error || running}
                  onClick={() => replace(promote(base, target, selected.value))}
                >
                  {es ? 'Usar como variante B' : 'Use as variant B'}
                </button>
              </p>
              <div className="compare-scroll">
                <table>
                  <thead>
                    <tr>
                      <th>{parameter}</th>
                      <th>min</th>
                      <th>{es ? 'Modo' : 'Mode'}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {samples.map((s, i) => (
                      <tr key={i} aria-selected={i === index} onClick={() => select(i)}>
                        <td>
                          <button className="model-link" onClick={() => select(i)}>
                            {s.value}
                          </button>
                        </td>
                        <td>{s.error ?? timeLabel(s.times!.first, es)}</td>
                        <td>{modeLabel(s.times?.governing, es)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </>
      )}
    </div>
  )
}
