import { useReportPages } from './useReportPages'
import { MechanicsAnnex } from './MechanicsAnnex'
import { useTracking } from './useTracking'
import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import { DIM_KEYS, translateError, type BuilderState, type Inspected } from './builder'
import { DocumentLanguage, useLang, useT } from './i18n'
import { fieldLabel, rowsOf, type Bar } from './reinforcement'
import type { Report } from './report'
import { outcomeMessage, reportRows, type Format, type Trace } from './reportData'
import { TemperatureAnnex, ThermalAnnex, ValidationAnnex } from './ReportAnnexes'
import { ReportInspector } from './ReportInspector'
import { Plot } from './ResistancePanel'
import { resistanceCurves } from './resistanceCurves'
import type { Check, Failure } from './resistance'
import { gasIso834 } from './tt'
import type { SolverResult } from './types'
import './report.css'
import './reportPages.css'

type Settings = { report: Report; update: (next: Report) => void }
type Props = Settings & {
  state: BuilderState
  r: SolverResult
  seek: (m: number) => void
  bars: Bar[]
  check?: Check | null
  trace?: Trace | null
  incomplete: boolean
  inspection: Inspected | null
}
const DerivationAnnex = lazy(() => import('./DerivationAnnex'))
const annexes = ['A', 'B', 'C', 'D', 'E', 'F'] as const
const methods = ['isotherm500', 'zones', 'shear'] as const
function Configure({ report, update }: Settings) {
  const dialog = useRef<HTMLDialogElement>(null)
  const t = useT(),
    d = t.report
  return (
    <>
      <button className="lab-button" onClick={() => dialog.current?.showModal()}>
        {d.configure}
      </button>
      <dialog
        ref={dialog}
        className="m-auto w-[440px] max-w-[94vw] rounded-xl p-6 backdrop:bg-slate-950/40"
        aria-label={d.configure}
      >
        <div className="grid gap-3">
          <h2 className="text-xl font-semibold">
            {d.configure} · {t.editor.report}
          </h2>
          <label className="lab-label">
            {d.language}
            <select
              className="lab-field"
              value={report.language}
              onChange={(e) => update({ ...report, language: e.target.value === 'es' ? 'es' : 'en' })}
            >
              <option value="es">Español</option>
              <option value="en">English</option>
            </select>
          </label>
          <label className="lab-label">
            {t.results.direction}
            <select
              className="lab-field"
              value={report.directions}
              onChange={(e) => update({ ...report, directions: e.target.value === 'auto' ? 'auto' : 'both' })}
            >
              <option value="auto">{t.results.auto}</option>
              <option value="both">{t.results.both}</option>
            </select>
          </label>
          <fieldset>
            <legend className="font-semibold">{d.annexes}</legend>
            {annexes.map((key) => (
              <label key={key} className="flex items-center gap-2 py-1">
                <input
                  type="checkbox"
                  checked={report.annexes.includes(key)}
                  onChange={(e) =>
                    update({
                      ...report,
                      methods: key === 'F' && !report.methods.length ? [...methods] : report.methods,
                      annexes: e.target.checked
                        ? [...report.annexes, key].sort((a, b) => a.localeCompare(b))
                        : report.annexes.filter((a) => a !== key),
                    })
                  }
                />
                {key} · {d[key]}
              </label>
            ))}
            {report.annexes.includes('F') && (
              <fieldset className="ml-5 border-l-2 border-blue-200 pl-3">
                <legend className="sr-only">{d.F}</legend>
                {methods.map((method) => (
                  <label key={method} className="flex items-center gap-2 py-1">
                    <input
                      type="checkbox"
                      checked={report.methods.includes(method)}
                      onChange={(e) => {
                        const next = e.target.checked
                          ? [...report.methods, method]
                          : report.methods.filter((m) => m !== method)
                        update({
                          ...report,
                          methods: next,
                          annexes: next.length ? report.annexes : report.annexes.filter((a) => a !== 'F'),
                        })
                      }}
                    />
                    {t.results[method]}
                  </label>
                ))}
              </fieldset>
            )}
          </fieldset>
          <p className="text-xs text-slate-600">{d.privacy}</p>
          {(['project', 'element', 'author', 'notes'] as const).map((key) => {
            const Field = key === 'notes' ? 'textarea' : 'input'
            return (
              <label className="lab-label" key={key}>
                {d[key]}
                <Field
                  className="lab-field"
                  value={report.identity?.[key] ?? ''}
                  onChange={(e) =>
                    update({ ...report, identity: { ...report.identity, [key]: e.target.value } })
                  }
                />
              </label>
            )
          })}
          <button className="lab-button lab-primary" onClick={() => dialog.current?.close()}>
            {d.done}
          </button>
        </div>
      </dialog>
    </>
  )
}

export function ReportPanel(props: Props) {
  const { report, update, r, seek } = props
  const t = useT()
  const [preview, setPreview] = useState(false)
  const [count, setCount] = useState(0)
  return (
    <div className={preview ? 'review preview' : 'review'}>
      <div className="review-tools">
        <strong>{t.report.review}</strong>
        <label>
          {t.time} <b>{report.minute} min</b>
          <input
            type="range"
            min={0}
            max={r.minutes}
            value={report.minute}
            onChange={(e) => seek(e.target.valueAsNumber)}
          />
        </label>
        <span aria-live="polite">
          {count ? t.report.pages + ' ' + count : t.report.preparing} · {report.language.toUpperCase()}
        </span>
        <div className="review-views">
          <button
            type="button"
            className="lab-button"
            aria-pressed={!preview}
            onClick={() => setPreview(false)}
          >
            {t.report.continuous}
          </button>
          <button
            type="button"
            className="lab-button"
            aria-label={t.report.preview}
            aria-pressed={preview}
            onClick={() => setPreview(true)}
          >
            A4
          </button>
        </div>
        <Configure report={report} update={update} />
        <button
          type="button"
          className="lab-button lab-primary"
          disabled={!count}
          onClick={() => window.print()}
        >
          {t.report.print}
        </button>
      </div>
      <DocumentLanguage lang={report.language}>
        <Document {...props} preview={preview} onCount={setCount} />
      </DocumentLanguage>
    </div>
  )
}

function Document({
  report,
  state,
  r,
  seek,
  bars,
  check,
  trace,
  incomplete,
  inspection,
  preview,
  onCount,
}: Props & { preview: boolean; onCount: (count: number) => void }) {
  const t = useT(),
    d = t.report,
    labels = t.results
  const { lang } = useLang()
  const { minute, identity } = report
  const slab = state.template === 'slab'
  const tracking = useTracking(r, report, bars, slab)
  const reinforcement = state.mechanical?.reinforcement
  const stirrups = reinforcement?.stirrups
  const governing = check?.shear.points[minute].governing
  const [date] = useState(() => new Date())
  const [selection, select] = useState('')
  const [active, setActive] = useState('summary')
  const root = useRef<HTMLDivElement>(null)
  const unsupported = check?.isotherm500.points[minute].sagging.status === 'slab_lateral_exposure'
  const mechanics = check && !unsupported ? check : null
  const pending = !!bars.length && (check === undefined || (!!mechanics && trace === undefined))
  const { source, sheets, count } = useReportPages(d.notice, pending)
  useEffect(() => onCount(count), [count, onCount])
  const sections = [
    'summary' as const,
    ...(mechanics || identity?.notes ? ['history' as const] : []),
    ...annexes.filter(
      (a) => report.annexes.includes(a) && (a === 'A' || a === 'B' || (a === 'C' ? check : mechanics)),
    ),
  ]
  useEffect(() => {
    const update = () => {
      const sections = root.current?.querySelectorAll<HTMLElement>(preview ? '.sheet-frame' : 'section') ?? []
      let current = 'summary'
      for (const section of sections)
        if (section.getBoundingClientRect().top <= 145) current = section.dataset.part ?? section.id
      if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2)
        current = sections[sections.length - 1]?.dataset.part ?? sections[sections.length - 1]?.id ?? current
      setActive(current)
    }
    update()
    window.addEventListener('scroll', update, { passive: true })
    return () => window.removeEventListener('scroll', update)
  }, [check, report.annexes, identity?.notes, preview, count])
  const go = (id: string) => {
    const part = id.startsWith('detail-') ? document.getElementById(id)?.closest('section')?.id : id
    const target = preview
      ? (sheets.current?.querySelector('[data-detail="' + id + '"]') ??
        sheets.current?.querySelector('[data-part="' + part + '"]'))
      : document.getElementById(id)
    target?.scrollIntoView()
  }
  const fmt: Format = (v, digits = 2) =>
    v == null ? '—' : v.toLocaleString(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits })
  const rows = mechanics ? reportRows(mechanics, minute, report.directions, slab) : []
  const selected = rows.find((row) => row.key === selection) ?? rows[0]
  const curves = mechanics ? resistanceCurves(mechanics, report.directions, labels) : null
  const flex = rows.find((row) => row.method === 'isotherm500' && row.comparison)?.comparison
  const shear = rows.find((row) => row.method === 'shear')?.comparison
  const failure = (f?: Failure) =>
    !f
      ? '—'
      : f.status === 'failed'
        ? fmt(f.minute) + ' min'
        : f.status === 'survived'
          ? '> ' + f.through_min + ' min'
          : labels.unknown + ' ' + labels.from + ' ' + f.first_unknown_min + ' min'
  const problem = incomplete
    ? t.editor.incomplete
    : inspection && !inspection.ok
      ? translateError(
          inspection.code,
          { ...inspection.params, path: fieldLabel(String(inspection.params.path ?? ''), t.editor, slab) },
          t,
          state.template,
        ).message
      : !bars.length
        ? labels.noBars
        : unsupported
          ? labels.unsupported
          : check === null
            ? labels.error
            : !check
              ? labels.calculating
              : null
  const metrics =
    flex || shear
      ? [
          [d.class, flex?.rating ? 'R' + flex.rating : '—'],
          [d.failM, failure(flex?.failure)],
          [d.failV, failure(shear?.failure)],
        ]
      : [
          [t.duration, r.minutes + ' min'],
          [t.gas, fmt(gasIso834(minute), 1) + ' °C'],
          [d.nodes, String(r.metadata.node_count)],
        ]
  return (
    <div className="review-layout" lang={lang} ref={root}>
      <nav aria-label={d.index} className="review-index">
        <strong>{d.index}</strong>
        {sections.map((id) => (
          <button key={id} aria-current={active === id ? 'location' : undefined} onClick={() => go(id)}>
            <span>{id.length === 1 ? id : '·'}</span>
            {d[id]}
          </button>
        ))}
      </nav>
      <div className="report-column">
        <article ref={source} className="continuous-report" inert={preview}>
          <section id="summary">
            <div className="folio masthead">
              <span>
                Calcina v{__APP_VERSION__} · {d.title}
              </span>
              <span>EN 1992-1-2:2004 · {date.toLocaleDateString(lang)}</span>
            </div>
            <div className="folio">
              {d.summary} · {minute} min
            </div>
            <h1>
              {mechanics ? d.resistance : t.editor.thermal}
              {identity?.element && <> · <span data-cover-field={d.element}>{identity.element}</span></>}
            </h1>
            <p>
              {identity?.project && <span data-cover-field={d.project}>{identity.project}</span>}
              {identity?.project && identity.author && ' · '}
              {identity?.author && <span data-cover-field={d.author}>{identity.author}</span>}
            </p>
            <p>
              {t.builder.templates[state.template]} ·{' '}
              {DIM_KEYS[state.template].map((key) => key + ' = ' + state.dims[key] + ' mm').join(' · ')} · ISO
              834 {slab && ' · ' + d.width}
            </p>
            {mechanics && (
              <p data-cover-field={t.editor.reinforcement}>
                {rowsOf(reinforcement)
                  .map(
                    ({ face, row }) =>
                      t.editor[face] + ' ' + row.n + 'Ø' + row.diameter_mm + ' (a = ' + row.a_mm + ' mm)',
                  )
                  .join(' · ')}
                {stirrups &&
                  ' · ' +
                    t.editor.stirrups +
                    ' Ø' +
                    stirrups.diameter_mm +
                    ' / ' +
                    stirrups.spacing_mm +
                    ' mm'}
              </p>
            )}
            <dl className="metrics">
              {metrics.map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
            {problem && (
              <p role="status" className="notice">
                {(incomplete || (inspection && !inspection.ok) || unsupported || check === null) && (
                  <b>{d.blocked} </b>
                )}
                {problem}
              </p>
            )}
            {!mechanics && tracking.curves.length > 1 && (
              <dl className="specs">
                {tracking.curves.slice(1).map((c) => (
                  <div key={c.label}>
                    <dt>{c.label}</dt>
                    <dd>{fmt(c.values[minute], 1)} °C</dd>
                  </div>
                ))}
              </dl>
            )}
            {mechanics && (
              <>
                <h2>
                  {flex || shear ? d.checks : labels.capacity} · {minute} min
                </h2>
                <div className="scroll-table">
                  <table>
                    <thead>
                      <tr>
                        {[labels.method, labels.action, labels.capacity, 'E/R'].map((h) => (
                          <th key={h}>{h}</th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {rows.map((row) => {
                        const ratio = row.comparison?.ratio
                        return (
                          <tr key={row.key} className={row === selected ? 'selected' : ''}>
                            <th>
                              <button
                                aria-pressed={row === selected}
                                onClick={() => {
                                  select(row.key)
                                  if (matchMedia('(max-width:800px)').matches)
                                    root.current?.querySelector('aside')?.scrollIntoView({ block: 'center' })
                                }}
                              >
                                {labels[row.method]}{' '}
                                {row.direction ? (row.direction === 'sagging' ? '(+)' : '(−)') : ''}
                              </button>
                            </th>
                            <td>{row.comparison ? fmt(row.comparison.action) + ' ' + row.unit : '—'}</td>
                            <td>
                              <b>
                                {row.capacity == null ? labels.unknown : fmt(row.capacity) + ' ' + row.unit}
                              </b>
                            </td>
                            <td>
                              {ratio == null ? (
                                '—'
                              ) : (
                                <span className={ratio > 1 ? 'exceeded' : ''}>
                                  <meter min="0" max="1" value={Math.min(ratio, 1)} /> {fmt(100 * ratio)} %
                                </span>
                              )}
                            </td>
                          </tr>
                        )
                      })}
                    </tbody>
                  </table>
                </div>
                <p>
                  {!flex && !shear
                    ? d.noActions
                    : shear && state.mechanical?.actions?.m_ed_fi_knm === 0
                      ? d.zeroMoment
                      : !flex || !shear
                        ? labels.partial
                        : null}{' '}
                  {labels.scope}
                </p>
                {rows.some(
                  (row) =>
                    row.method !== 'shear' &&
                    row.direction &&
                    mechanics[row.method].points[minute][row.direction].status.startsWith('no_'),
                ) && <p className="notice">{d.loss}</p>}
                {rows
                  .filter((row) => (row.comparison?.ratio ?? 0) > 1)
                  .map((row) => (
                    <p className="notice" key={row.key}>
                      {labels[row.method]} · {d.overload}
                    </p>
                  ))}
                {curves?.gaps && <p className="notice">{labels.gap}</p>}
                {rows
                  .filter((row) => row.capacity === null)
                  .map((row) => (
                    <p key={row.key} className="notice">
                      {labels[row.method]} {row.direction && labels[row.direction]} ·{' '}
                      {row.method === 'shear'
                        ? trace?.shear.directions
                            .map((s) => outcomeMessage(s.outcome, t))
                            .filter(Boolean)
                            .join(' ') || (trace === undefined ? t.computing : d.unavailable)
                        : d.equilibrium}
                    </p>
                  ))}
              </>
            )}
            <p className="notice">
              <b>{d.notice}</b> {t.spallingShort} {mechanics && d.limits}
            </p>
          </section>
          {sections.includes('history') && (
            <section id="history">
              {curves && (
                <>
                  <h2>
                    {d.history} · 0–{r.minutes} min
                  </h2>
                  <div className="history-grid">
                    <Plot
                      title={labels.flexure}
                      unit={rows[0].unit}
                      curves={curves.flex}
                      minute={minute}
                      seek={seek}
                    />
                    <Plot
                      title={labels.shear}
                      unit={slab ? 'kN/m' : 'kN'}
                      curves={curves.force}
                      minute={minute}
                      seek={seek}
                    />
                  </div>
                  {governing && !flex && (
                    <p>
                      {labels.shear} · {d.governing} · {labels[governing]}
                    </p>
                  )}
                  <p>
                    {d.compare} · {labels.failure}{' '}
                    {failure(
                      rows.find((row) => row.method === 'zones' && row.comparison)?.comparison?.failure,
                    )}
                  </p>
                </>
              )}
              {identity?.notes && (
                <>
                  <h3>{d.notes}</h3>
                  <p className="whitespace-pre-wrap">{identity.notes}</p>
                </>
              )}
            </section>
          )}
          {annexes
            .filter((a) => sections.includes(a))
            .map((a) => (
              <section key={a} id={a}>
                <div className="folio">
                  {a} · {minute} min
                </div>
                <h2>{d[a]}</h2>
                {a === 'A' && <ThermalAnnex {...{ r, report, bars, tracking, seek, fmt }} />}
                {a === 'B' && <ValidationAnnex fmt={fmt} />}
                {(a === 'D' || a === 'E') && mechanics && (
                  <MechanicsAnnex annex={a} {...{ trace, rows, bars, r, fmt, minute }} check={mechanics} />
                )}
                {a === 'F' && mechanics && (
                  <Suspense
                    fallback={
                      <p data-loading="" role="status">
                        {t.computing}
                      </p>
                    }
                  >
                    <DerivationAnnex {...{ report, trace, rows, fmt }} />
                  </Suspense>
                )}
                {a === 'C' && check && (
                  <TemperatureAnnex
                    {...{ bars, check, minute, trace, fmt }}
                    stirrups={!!state.mechanical?.reinforcement?.stirrups}
                  />
                )}
              </section>
            ))}
        </article>
        {preview && !count && <p role="status">{d.preparing}</p>}
        <div className="report-pages" ref={sheets} />
      </div>
      <ReportInspector
        {...{ rows, selected, select, trace, r, bars, minute, fmt }}
        governing={governing}
        jump={(id) => go(id)}
        annexes={sections}
      />
    </div>
  )
}
