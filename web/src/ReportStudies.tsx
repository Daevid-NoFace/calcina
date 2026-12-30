import { useState } from 'react'
import { useLang } from './i18n'
import { solverProject, type BuilderState } from './builder'
import { capacity, delta, demand, download, modeLabel, series, timeLabel, type Compare } from './comparison'
import {
  calculateStudy,
  kinds,
  relevant,
  staleStudies,
  type Kind,
  type Options,
  type Studies,
  type Study,
  defaults,
} from './studies'
import { pack, projectFile, referenceResults, type Configs, type Restored } from './reportBundle'
import { rowsOf } from './reinforcement'
import { Grid, History } from './ReportDataViews'

export type Session = {
  conflict: boolean
  state: BuilderState
  b?: BuilderState
  studies: Studies
  options: Options
  setOptions: (o: Options) => void
  capture: (k: Kind, s: Study) => void
  compare: Compare
  fields?: string
  restored?: Restored
}
const labels = (es: boolean) =>
  es
    ? { variants: 'Variantes A/B', models: 'Bisby y Saafi', sweep: 'Barrido' }
    : { variants: 'Variants A/B', models: 'Bisby and Saafi', sweep: 'Sweep' }
const units = { temperature: '°C', moment: 'kN·m', shear: 'kN', time: 'min' }
export function StudySettings({
  session,
  frames,
  check,
  disabled,
}: {
  session: Session
  frames: Float32Array
  check: unknown
  disabled: boolean
}) {
  const es = useLang().lang === 'es'
  const { state, b, options, setOptions, studies, capture, compare, fields } = session
  const [anonymous, anon] = useState(true)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const stale = staleStudies(studies, options, state, b, session.conflict)
  const samples = studies.sweep?.samples
  const total = studies.sweep?.config.values?.length
  function toggle(k: Kind, add: boolean) {
    if (
      add &&
      k === 'sweep' &&
      samples &&
      samples.length !== total &&
      !confirm((es ? '¿Incluir barrido incompleto? ' : 'Include incomplete sweep? ') + samples.length + '/' + total)
    )
      return
    setOptions({ ...options, include: add ? [...options.include, k] : options.include.filter((x) => x !== k) })
  }
  async function run(recalculate: boolean) {
    setBusy(true)
    setError('')
    try {
      if (recalculate) {
        for (const k of stale) {
          const study = studies[k]!
          if ((k === 'variants' || study.config.base === 'B') && session.conflict)
            throw Error(es ? 'Sincroniza B en Comparación.' : 'Synchronize B in Comparison.')
          capture(k, await calculateStudy(k, study.config, solverProject(state), b && solverProject(b), compare))
        }
        return
      }
      const configs: Configs = {},
        valid: Studies = {}
      for (const k of options.include) {
        configs[k] = studies[k]!.config
        valid[k] = studies[k]
      }
      const zip = await pack(
        { a: projectFile(state, anonymous), b: b && projectFile(b, anonymous), fields, options, configs },
        { frames, results: referenceResults(check, valid) },
        __APP_VERSION__,
      )
      download('calcina.zip', new Blob([zip.slice()], { type: 'application/zip' }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  return (
    <div className="report-settings">
      <fieldset className="report-options">
        <legend>G · {es ? 'Comparación' : 'Comparison'}</legend>
        {kinds.map((k) => (
          <label key={k}>
            <input
              type="checkbox"
              disabled={!studies[k] || busy}
              checked={options.include.includes(k)}
              onChange={(e) => toggle(k, e.target.checked)}
            />
            {labels(es)[k]}
            {k === 'sweep' && samples ? ' · ' + samples.length + '/' + total : ''}
          </label>
        ))}
        {options.include.includes('sweep') && samples && (
          <label>
            <input
              type="checkbox"
              checked={options.full}
              onChange={(e) => setOptions({ ...options, full: e.target.checked })}
            />
            {es ? 'Tabla completa' : 'Full table'} · ≈ {Math.ceil(samples.length / 26)} {es ? 'páginas' : 'pages'}
          </label>
        )}
      </fieldset>
      {!!stale.length && (
        <div role="alert">
          <p>
            {es ? 'Recalcula o desmarca' : 'Recalculate or uncheck'} · {stale.map((k) => labels(es)[k]).join(', ')}
          </p>
          <button className="lab-button" disabled={busy} onClick={() => void run(true)}>
            {es ? 'Recalcular' : 'Recalculate'}
          </button>
        </div>
      )}
      <details>
        <summary>{es ? 'Reproducibilidad · ZIP' : 'Reproducibility · ZIP'}</summary>
        <p>{es ? 'Tolerancias absolutas' : 'Absolute tolerances'}</p>
        {Object.entries(options.tolerances).map(([key, v]) => (
          <label className="model-label" key={key}>
            {units[key as keyof typeof units]}
            <input
              className="lab-field"
              type="number"
              min={0}
              step="any"
              value={v}
              onChange={(e) => {
                const n = e.currentTarget.valueAsNumber
                if (Number.isFinite(n) && n >= 0)
                  setOptions({ ...options, tolerances: { ...options.tolerances, [key]: n } })
              }}
            />
          </label>
        ))}
        <label className="model-check">
          <input type="checkbox" checked={anonymous} onChange={(e) => anon(e.target.checked)} />
          {es ? 'Anonimizar A y B' : 'Anonymize A and B'}
        </label>
        <button className="lab-button" disabled={disabled || busy || !!stale.length} onClick={() => void run(false)}>
          {es ? 'Exportar ZIP' : 'Export ZIP'}
        </button>
      </details>
      {error && <p role="alert">{error}</p>}
    </div>
  )
}

export function ComparisonAnnex({ session, minute }: { session: Session; minute: number }) {
  const es = useLang().lang === 'es'
  const suffix = session.state.template === 'slab' ? '/m' : ''
  return (
    <section id="G">
      <div className="folio">G · {minute} min</div>
      <h2>{es ? 'Comparación' : 'Comparison'}</h2>
      {session.options.include.map((k) => {
        const { config, pair, samples } = session.studies[k]!
        const names = k === 'models' ? ['Bisby', 'Saafi'] : ['A', 'B']
        const title = labels(es)[k] + (k === 'variants' ? '' : ' · ' + config.base)
        if (pair)
          return (
            <div key={k} className="mechanics-case">
              <h3>{title}</h3>
              {k === 'variants' && session.b && (
                <Grid
                  head={[
                    es ? 'Variante' : 'Variant',
                    es ? 'Fila' : 'Row',
                    'n',
                    'Ø [mm]',
                    'a [mm]',
                    'Material',
                    'f_fu [MPa]',
                  ]}
                  rows={[session.state, session.b].flatMap((state, i) =>
                    rowsOf(state.mechanical?.reinforcement).map(({ face, i: index, row }) => {
                      const material = row.material
                      return [
                        names[i],
                        (face === 'top' ? (es ? 'Superior' : 'Top') : es ? 'Inferior' : 'Bottom') + ' ' + (index + 1),
                        row.n,
                        row.diameter_mm,
                        row.a_mm,
                        material?.type === 'gfrp' ? 'GFRP · ' + (material.model ?? '—') : es ? 'Acero' : 'Steel',
                        material?.type === 'gfrp' ? material.f_fu_mpa : null,
                      ]
                    }),
                  )}
                />
              )}
              <Grid
                head={[
                  es ? 'Variante' : 'Variant',
                  es ? 'Método' : 'Method',
                  'M [kN·m' + suffix + ']',
                  'V [kN' + suffix + ']',
                  es ? 'Primer fallo' : 'First failure',
                  es ? 'Modo' : 'Mode',
                ]}
                rows={[pair.a, pair.b].map((v, i) => [
                  names[i],
                  v.method.toUpperCase(),
                  v.actions.m_ed_fi_knm,
                  v.actions.v_ed_fi_kn,
                  timeLabel(v.times.first, es),
                  modeLabel(v.times.governing, es),
                ])}
              />
              <p>
                Δt ={' '}
                {pair.failure_delta_min == null
                  ? es
                    ? 'No comparable'
                    : 'Not comparable'
                  : pair.failure_delta_min.toFixed(2) + ' min'}{' '}
                · Δ = {names[1]} − {names[0]}
              </p>
              <Grid
                head={['t = ' + minute + ' min', ...names, 'Δ']}
                rows={series.map((metric, i) => [
                  ['M+', 'M−', 'V'][i] + ' [' + (i === 2 ? 'kN' : 'kN·m') + suffix + ']',
                  capacity(pair.a, metric, minute)?.toFixed(4),
                  capacity(pair.b, metric, minute)?.toFixed(4),
                  delta(pair, metric, minute)?.toFixed(4),
                ])}
              />
              {[pair.a, pair.b].map(
                (v, i) =>
                  v.shear_error && (
                    <p key={i}>
                      {names[i]} · {es ? 'Falta f_fb. Cortante sin evaluar.' : 'Missing f_fb. Shear unevaluated.'}
                    </p>
                  ),
              )}
              {series.map((metric, i) => (
                <History
                  key={metric}
                  title={['M+', 'M−', 'V'][i] + ' [' + (i === 2 ? 'kN' : 'kN·m') + suffix + '] / min'}
                  lines={[
                    ...[pair.a, pair.b].map((v, j) => ({
                      label: names[j],
                      data: pair.differences.map((d) => capacity(v, metric, d.minute)),
                    })),
                    ...[pair.a, pair.b].flatMap((v, j) =>
                      demand(v, metric) == null
                        ? []
                        : [
                            {
                              label: names[j] + ' · ' + demand(v, metric),
                              dashed: true,
                              data: pair.differences.map(() => demand(v, metric)),
                            },
                          ],
                    ),
                  ]}
                />
              ))}
            </div>
          )
        if (!samples) return null
        const target = config.target!,
          total = config.values!.length,
          partial = samples.length < total
        const observed = samples.flatMap((s) => (s.times?.first && 'minute' in s.times.first ? [s.times.first.minute] : []))
        const failed = samples.filter((s) => s.error).length
        return (
          <div className="mechanics-case" key={k}>
            <h3>
              {title} · {target.parameter}{' '}
              {target.face &&
                (target.face === 'top' ? (es ? 'Superior' : 'Top') : es ? 'Inferior' : 'Bottom') +
                  ' ' +
                  (target.row! + 1)}
            </h3>
            <p>
              {samples.length}/{total} · {failed} {es ? 'inválidas' : 'invalid'} · {observed.length}{' '}
              {es ? 'fallos observados' : 'observed failures'}
              {observed.length
                ? ' · ' + Math.min(...observed).toFixed(2) + ' – ' + Math.max(...observed).toFixed(2) + ' min'
                : ''}
            </p>
            {partial && (
              <p className="notice">
                {es ? 'Barrido incompleto. Muestras pendientes' : 'Incomplete sweep. Pending samples'} ·{' '}
                {total - samples.length}.{' '}
                {es ? 'Solo se describen las muestras evaluadas.' : 'Only evaluated samples are summarized.'}
              </p>
            )}
            <History
              title={'t [min] / ' + target.parameter}
              x={samples.map((s) => s.value)}
              markers={samples.map((s) => s.times?.first?.status === 'survived')}
              lines={[
                {
                  label: es ? 'Primer fallo' : 'First failure',
                  data: samples.map((s) => {
                    const f = s.times?.first
                    return f && 'minute' in f ? f.minute : f?.status === 'survived' ? f.through_min : null
                  }),
                },
              ]}
            />
            <p>
              ▲ {es ? 'Sin fallo observado' : 'No observed failure'} ·{' '}
              {session.options.full
                ? es
                  ? 'Tabla completa'
                  : 'Full table'
                : es
                  ? 'Muestras relevantes'
                  : 'Selected samples'}
            </p>
            <Grid
              head={[target.parameter, 'min', es ? 'Modo' : 'Mode']}
              rows={(session.options.full ? samples : relevant(samples)).map((s) => [
                s.value,
                s.error ?? timeLabel(s.times!.first, es),
                modeLabel(s.times?.governing, es),
              ])}
            />
          </div>
        )
      })}
    </section>
  )
}

export function Reproduction({ session }: { session: Session }) {
  const es = useLang().lang === 'es',
    r = session.restored,
    t = r?.options.tolerances ?? session.options.tolerances
  const custom =
    r && Object.entries(defaults.tolerances).some(([k, v]) => r.options.tolerances[k as keyof typeof units] !== v)
  const usual = Object.entries(defaults.tolerances)
    .map(([k, v]) => (es ? String(v).replace('.', ',') : v) + ' ' + units[k as keyof typeof units])
    .join(' · ')
  return (
    <>
      <p>
        {es ? 'Tolerancias de reproducción' : 'Reproduction tolerances'} · {t.temperature} °C · {t.moment} kN·m ·{' '}
        {t.shear} kN · {t.time} min · {es ? 'Estados y modos exactos' : 'Exact states and modes'}
      </p>
      {r && (
        <>
          <h3>
            ZIP · {r.version} → {__APP_VERSION__}
          </h3>
          <p>
            {es ? 'Desviaciones al importar fuera de tolerancia' : 'Import differences outside tolerance'} ·{' '}
            {r.differences.filter((d) => d.outside).length}
          </p>
          {custom && (
            <p className="notice" role="note">
              {es
                ? 'El ZIP trae tolerancias distintas de las predeterminadas'
                : 'This ZIP uses tolerances other than the defaults'}{' '}
              ({usual}).
            </p>
          )}
          {!!r.differences.length && (
            <Grid
              head={[
                es ? 'Magnitud' : 'Quantity',
                'Original',
                es ? 'Recálculo' : 'Recalculated',
                'Δ',
                '±',
              ]}
              rows={r.differences.map((d) => [
                d.path,
                d.original,
                d.current,
                d.delta?.toPrecision(5),
                d.outside ? '!' : '✓',
              ])}
            />
          )}
        </>
      )}
    </>
  )
}
