import { FireCycle } from './FireWorkspace'
import type { SolverResult } from './types'
import { Inspector } from './Workspace'
import { useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { faces, type Face, type Actions } from './reinforcement'
import { moment, shear, type Check, type Failure } from './resistance'
import { Timeline, usePlayback } from './Timeline'

type End = {
  hottest: ({ temperature_c: number } | null)[]
  first_reached_min: number | null
}
type Anchorage = {
  row: number
  t_g_c: number | null
  start: End
  end: End
  status: 'reached' | 'below_tg' | 'unevaluated'
  first_minute?: number
}

export type AciCheck = {
  bar_temperatures_c: number[][]
  actions: Actions
  flexure: Check['isotherm500']
  shear: Check['shear'] | null
  shear_error?: string
  times: Record<'first' | 'flexure' | 'shear', Failure | null>
  anchorage: Record<Face, Anchorage[]>
}

type Props = {
  r?: SolverResult | null
  data?: AciCheck
  unsupported: boolean
  error?: string | null
  minute: number
  duration: number
  seek: (minute: number) => void
  imported: boolean
  load: (fields?: string) => void
  edit: () => void
  slab: boolean
  /** Largest fields file accepted [bytes]. */
  maxBytes?: number
}

export function AciPanel({ r, data, unsupported, error, minute, duration, seek, imported, load, edit, slab, maxBytes }: Props) {
  const es = useLang().lang === 'es'
  const t = useT()
  const playback = usePlayback(true, minute, duration, seek)
  const input = useRef<HTMLInputElement>(null)
  const [failure, setFailure] = useState<'read' | 'size' | null>(null)
  const unknown = es ? 'Sin evaluar' : 'Unevaluated'
  const time = (f: Failure | null) => {
    if (!f) return es ? 'Sin demanda' : 'No demand'
    if (f.status === 'fire_not_completed') return es ? 'Incendio no completado' : 'Fire not completed'
    if ('minute' in f) return f.minute.toFixed(2) + ' min'
    if (f.status === 'survived') return '> ' + f.through_min + ' min'
    return es ? 'Indeterminado' : 'Indeterminate'
  }
  const flex = data?.flexure.points[minute]
  const force = data?.shear?.points[minute].resistance_n
  const unit = slab ? '/m' : ''
  const value = (v?: number | null) => v == null ? '—' : v.toFixed(2)
  const end = (history: End) => {
    const count = history.hottest.filter(Boolean).length
    const reached = history.first_reached_min
    const temperature = history.hottest[minute]?.temperature_c
    return (temperature == null ? '—' : temperature.toFixed(1) + ' °C') + ' · ' + count + '/' + history.hottest.length + (reached == null ? '' : ' · ≥ Tg · ' + reached + ' min')
  }
  return <article className="aci-results">
    <Timeline {...playback} />
    <Inspector>
      <div className="model-panel">
        <h2>{es ? 'Temperatura de barras' : 'Bar temperatures'} · {minute} min</h2>
        {data?.bar_temperatures_c[minute]?.map((temp, i) =>
          <div className="model-line" key={i}><span>{t.editor.bar} {i + 1}</span><strong>{temp.toFixed(1)} °C</strong></div>)}
        {!data && <p>{unsupported ? unknown : error || t.results.calculating}</p>}
      </div>
    </Inspector>
    {r?.metadata.annex_a && data && <FireCycle r={r} check={data} minute={minute} seek={playback.seek} resistance />}
    <h2>GFRP · {minute} min</h2>
    {unsupported ? <p role="alert">{es ? 'Los estribos GFRP requieren una fila longitudinal GFRP para el cálculo mecánico. El cálculo térmico sigue disponible.' :
      'GFRP stirrups require a longitudinal GFRP row for mechanical checks. Thermal analysis remains available.'}</p> :
      error && !data ? <p role="alert">{error}</p> : !data || !flex ? <p>{t.results.calculating}</p> : <>
        <table>
          <thead><tr><th>ACI 440.11</th><th>{es ? 'Demanda' : 'Demand'}</th><th>{es ? 'Resistencia' : 'Capacity'}</th></tr></thead>
          <tbody>
            <tr><td>M+ [kN·m{unit}]</td><td>{value((data.actions?.m_ed_fi_knm ?? -1) >= 0 ? data.actions?.m_ed_fi_knm : null)}</td><td>{value(moment(flex.sagging))}</td></tr>
            <tr><td>M− [kN·m{unit}]</td><td>{value((data.actions?.m_ed_fi_knm ?? 0) < 0 ? data.actions?.m_ed_fi_knm : null)}</td><td>{value(moment(flex.hogging))}</td></tr>
            <tr><td>V [kN{unit}]</td><td>{value(data.actions?.v_ed_fi_kn)}</td><td>{force == null ? unknown : value(shear(force))}</td></tr>
          </tbody>
        </table>
        {data.shear_error && <p role="alert">{data.shear_error === 'missing_bend_strength'
          ? es ? 'Falta la resistencia de doblado f_fb del estribo.' : 'Missing stirrup bend strength f_fb.'
          : data.shear_error}</p>}
        <p>{es ? 'Flexión' : 'Bending'} · {time(data.times.flexure)}　{es ? 'Cortante' : 'Shear'} · {data.shear ? time(data.times.shear) : unknown}</p>
        <strong>{es ? 'Primer fallo' : 'First failure'} · {time(data.times.first)}</strong>
      </>}
    {(unsupported || data?.shear_error) && <p><button className="lab-button" onClick={edit}>{t.editor.stirrups}</button></p>}
    {!unsupported && <section>
      <h2>{es ? 'Anclajes · transición vítrea' : 'Anchorages · glass transition'}</h2>
      <p>{es ? 'Aviso térmico independiente del fallo mecánico. No verifica la adherencia.' : 'Thermal warning independent of mechanical failure. Does not verify bond capacity.'}</p>
      <input hidden ref={input} type="file" accept=".json,application/json" onChange={async event => {
        const node = event.currentTarget
        const file = node.files?.[0]
        if (!file) return
        node.value = ''
        if (maxBytes != null && file.size > maxBytes) return setFailure('size')
        try {
          const text = await file.text()
          if (input.current !== node) return
          if (!text.trim()) throw new Error()
          load(text)
          setFailure(null)
        } catch { setFailure('read') }
      }} />
      <button className="lab-button" onClick={() => input.current?.click()}>{es ? 'Cargar campos JSON' : 'Load JSON fields'}</button>
      {imported && <button className="lab-button" onClick={() => { setFailure(null); load() }}>{es ? 'Quitar campos' : 'Clear fields'}</button>}
      {data && error && <p role="alert">{es ? 'Campos rechazados' : 'Fields rejected'} · {error}</p>}
      {failure === 'read' && <p role="alert">{es ? 'No se pudo leer el archivo.' : 'Could not read the file.'}</p>}
      {failure === 'size' && maxBytes != null && <p role="alert">{es
        ? `El archivo supera el límite de ${(maxBytes / 1048576).toLocaleString('es', { maximumFractionDigits: 1 })} MB para esta sección y duración.`
        : `The file is over the ${(maxBytes / 1048576).toLocaleString('en', { maximumFractionDigits: 1 })} MB limit for this section and duration.`}</p>}
      {data && faces.flatMap(face => data.anchorage[face].map(row =>
        <section key={face + row.row}>
          <strong>{t.editor[face]} {row.row + 1} · Tg {row.t_g_c == null ? '—' : row.t_g_c + ' °C'}</strong>
          <p>{es ? 'Inicio' : 'Start'} {end(row.start)}　{es ? 'Fin' : 'End'} {end(row.end)}</p>
          <p role={row.status === 'reached' ? 'alert' : 'status'}>{row.status === 'reached'
            ? (es ? 'Primera observación ≥ Tg' : 'First observation ≥ Tg') + ' · ' + row.first_minute + ' min'
            : row.status === 'below_tg' ? (es ? 'Por debajo de Tg' : 'Below Tg') : unknown}</p>
        </section>))}
    </section>}
  </article>
}
