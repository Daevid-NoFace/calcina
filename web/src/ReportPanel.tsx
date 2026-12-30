import {AciReport,type AciTrace} from './AciReport'
import type {AciCheck} from './AciPanel'
import {ComparisonAnnex,StudySettings,Reproduction,type Session} from './ReportStudies'
import {timeLabel} from './comparison'
import {staleStudies} from './studies'
import { fireName } from './projectV3'
import { useReportPages } from './useReportPages'
import { MechanicsAnnex } from './MechanicsAnnex'
import { useTracking } from './useTracking'
import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import { DIM_KEYS, translateError, type BuilderState, type Inspected } from './builder'
import { DocumentLanguage, useLang, useT, type Lang } from './i18n'
import { fieldLabel, rowsOf, type Bar } from './reinforcement'
import { outcomeMessage, reportRows, type Format, type Trace } from './reportData'
import { TemperatureAnnex, ThermalAnnex, ValidationAnnex } from './ReportAnnexes'
import { Plot } from './ResistancePanel'
import { resistanceCurves } from './resistanceCurves'
import { governing as governingCheck, type Check, type Failure } from './resistance'
import type { SolverResult } from './types'
import { FireSummary, TemperatureBasis } from './FireReport'
import { ThermalActions, type Settings } from './ReportSettings'
import { annexes, useReportLabels } from './reportLabels'
import { ReportControls, WorkedLink, PageButtons } from './ReportControls'
import { useWorkspace } from './Workspace'
import { Timeline, usePlayback } from './Timeline'
import './report.css'
import './reportPages.css'

type Props = Settings & {
  session:Session
  aci?:AciCheck
  aciTrace?:AciTrace
  checkError?:string
  traceFailed:boolean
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

export function ReportPanel(props: Props) {
  const { report, seek, r } = props
  const { lang } = useLang()
  const playback = usePlayback(true, report.minute, r.minutes, seek)
  return <>
    <Timeline {...playback} />
    <DocumentLanguage lang={report.language}>
      <Document {...props} seek={playback.seek} ui={lang} />
    </DocumentLanguage>
  </>
}

function Document({
  report, state, r, seek, bars, check, trace, incomplete, inspection, update, ui, aci, aciTrace, session, traceFailed, checkError,
}: Props & { ui: Lang }) {
  const { compact, setInspectorOpen } = useWorkspace()
  const copy = useReportLabels()
  const [detail, setDetail] = useState(false)
  const [preview, setPreview] = useState(false)
  const [page, setPage] = useState(0)
  const t = useT(),
    d = t.report,
    labels = t.results
  const { lang } = useLang()
  const { minute, identity } = report
  const cycle = r.metadata.annex_a
  const slab = state.template === 'slab'
  const tracking = useTracking(r, report, bars, slab)
  const reinforcement = state.mechanical?.reinforcement
  const stirrups = reinforcement?.stirrups
  const frp = stirrups?.material?.type === 'gfrp' || rowsOf(reinforcement).some(x => x.row.material?.type === 'gfrp')
  const governing = check?.shear.points[minute].governing
  const [date] = useState(() => new Date())
  const [selection, select] = useState('')
  const [active, setActive] = useState('summary')
  const root = useRef<HTMLDivElement>(null)
  const unsupported = check?.isotherm500.points[minute].sagging.status === 'slab_lateral_exposure'
  const mechanics = check && !unsupported ? check : null
  const stale=staleStudies(session.studies,session.options,state,session.b,session.conflict)
  const longitudinal=rowsOf(reinforcement).some(x=>x.row.material?.type==='gfrp')
  const waiting=frp?longitudinal&&!!bars.length&&!checkError&&(!aci||(!aciTrace&&!traceFailed)):!!bars.length&&(check===undefined||!!mechanics&&trace===undefined)
  const pending=waiting||!!stale.length
  const aciProps=aci?{data:aci,report,bars,trace:aciTrace,slab}:null
  const { source, sheets, count } = useReportPages(d.notice, pending)
  const available = annexes.filter(a => a === 'A' || a === 'B' || aci || (a === 'C' ? check : mechanics))
  const sections = [
    'summary' as const,
    ...(mechanics || identity?.notes ? ['history' as const] : []),
    ...available.filter(a => report.annexes.includes(a)),
  ]
  useEffect(() => {
    root.current?.focus({ preventScroll: true })
  }, [])
  useEffect(() => {
    const scroller = root.current!
    const onScroll = () => {
      const blocks = scroller.querySelectorAll<HTMLElement>(preview ? '.sheet-frame' : 'section')
      const top = scroller.getBoundingClientRect().top + 36
      const end = scroller.scrollHeight - scroller.scrollTop <= scroller.clientHeight + 2
      let index = 0
      while (index + 1 < blocks.length && (end || blocks[index + 1].getBoundingClientRect().top <= top)) index++
      const block = blocks[index]
      if (!block) return
      setActive(block.dataset.part ?? block.id)
      if (preview) setPage(index)
    }
    onScroll()
    scroller.addEventListener('scroll', onScroll, { passive: true })
    return () => scroller.removeEventListener('scroll', onScroll)
  }, [check, report.annexes, identity?.notes, preview, count])

  function go(id: string, a4 = preview) {
    if (compact) setInspectorOpen(false)
    requestAnimationFrame(() => {
      const section = document.getElementById(id)
      const part = section?.closest('section')?.id ?? id
      const target = a4
        ? (sheets.current?.querySelector('[data-detail="' + id + '"]')?.closest('.sheet-frame') ??
          sheets.current?.querySelector('[data-part="' + part + '"]'))
        : section
      target?.scrollIntoView({ block: 'start' })
    })
  }
  function changeView(next: boolean) {
    if (preview === next) return
    setPreview(next)
    if (active === 'F' && detail && workedKey) go('detail-worked-' + workedKey, next)
    else go(active, next)
  }
  function showDetail(key: string) {
    select(key)
    setDetail(true)
    setInspectorOpen(true)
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
      : 'minute' in f
        ? fmt(f.minute) + ' min'
        : f.status === 'survived'
          ? '> ' + f.through_min + ' min'
          : f.status === 'fire_not_completed' ? (lang === 'es' ? 'Incendio no completado' : 'Fire not completed') : labels.unknown + ' ' + labels.from + ' ' + f.first_unknown_min + ' min'
  const problem = aci ? checkError || (traceFailed?labels.error:null) : frp&&!longitudinal ?
    (lang==='es'?'Los estribos GFRP requieren una fila longitudinal GFRP.':'GFRP stirrups require a longitudinal GFRP row.') : checkError || (incomplete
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
              : null)
  const worked = selected && report.methods.includes(selected.method)
    ? selected
    : rows.find(row => report.methods.includes(row.method))
  const workedKey = worked?.method === 'shear' ? governing ?? trace?.shear.directions[0]?.bending : worked?.key
  function goWorked() {
    if (worked && workedKey) {
      select(worked.key)
      setDetail(true)
      if (!compact) setInspectorOpen(true)
      go('detail-worked-' + workedKey)
    } else go('F')
  }

  const first = governingCheck(rows.flatMap(row => row.comparison ?? []))
  const metrics: { label: string; value: string; primary?: boolean; failed?: boolean }[] = aci ? [
    {label:lang==='es'?'Primer fallo':'First failure',value:timeLabel(aci.times.first,lang==='es')},
    {label:copy.bending,value:timeLabel(aci.times.flexure,lang==='es')},
    {label:d.failV,value:aci.shear?timeLabel(aci.times.shear,lang==='es'):d.unavailable},
  ] : flex || shear ? [
    { label: d.failV, value: failure(shear?.failure), primary: first.global === 'shear',
      failed: shear && 'minute' in shear.failure && shear.failure.minute <= minute },
    { label: copy.bending, value: failure(flex?.failure), primary: first.global === 'isotherm500',
      failed: flex && 'minute' in flex.failure && flex.failure.minute <= minute },
    { label: copy.rating, value: flex?.rating ? 'R' + flex.rating : '—' },
  ] : [
    { label: t.duration, value: r.minutes + ' min' },
    { label: t.gas.replace('{fire}', fireName(r.metadata.fire)), value: fmt(r.metadata.gas_c[minute], 1) + ' °C' },
    { label: copy.depth, value: Number.isFinite(r.d500[minute]) ? fmt(r.d500[minute], 1) + ' mm' : '—' },
  ]
  const faces = r.exposure.filter(code => code === 0).length
  const face = faces === 1 ? t.shell.face : t.shell.faces
  const exposed = faces === 1 ? t.shell.exposedOne : t.shell.exposed
  const thermalOnly = !bars.length && !aci
  const name = identity?.element || identity?.project || d.title
  const runningTitle = name.length > 64 ? Array.from(name).slice(0, 60).join('') + '…' : name
  return (
    <div className={preview ? 'review preview' : 'review'} lang={lang} ref={root} tabIndex={-1}
      role="region" aria-label={d.summary}>
      <DocumentLanguage lang={ui}>
        <ReportControls frp={frp} extra={<StudySettings session={session} frames={r.frames} check={aci??check??null}
          disabled={pending||!!checkError||incomplete||!inspection?.ok}/>} hasG={!!session.options.include.length} {...{ report, update, available, sections, active, count, preview, changeView, detail, setDetail }}
          inspection={{ rows, selected, select, trace, r, bars, minute, governing, jump: go }} />
        {preview && !!count && <PageButtons {...{ page, count }} go={i =>
          sheets.current?.children[i]?.scrollIntoView({ block: 'start' })} />}
      </DocumentLanguage>
      <div className="report-column">
        <article ref={source} className="continuous-report" inert={preview}>
          <section id="summary" className={thermalOnly ? 'report-thermal-summary' : ''} data-first={first.global}>
            <div className="folio masthead">
              <span><img src={import.meta.env.BASE_URL + 'calcina-logo-light.svg'} alt="Calcina" /></span>
              <span>
                <span className="report-title">{d.title}</span>
                <span className="report-running-title">{runningTitle}</span>　/　{aci?"ACI 440.11-22":"EN 1992-1-2:2004"}　/　{minute} min
              </span>
            </div>
            <div className="folio">
              {d.summary}　/　{minute} min
            </div>
            <h1>
              {mechanics || aci ? d.resistance : t.editor.thermal}
              {identity?.element && <> · <span data-cover-field={d.element}>{identity.element}</span></>}
            </h1>
            <p className="report-description">
              {identity?.project && <span className="report-project"><span data-cover-field={d.project}>{identity.project}</span>　/　</span>}
              {state.template === 'rect'
                ? state.dims.b + ' × ' + state.dims.h + ' mm'
                : t.builder.templates[state.template] + ' · ' +
                  DIM_KEYS[state.template].map(key => key + ' = ' + state.dims[key] + ' mm').join(' · ')}
              {slab && ' · ' + d.width}　/　{fireName(r.metadata.fire)} · {faces} {lang === 'es' ? face + ' ' + exposed : exposed + ' ' + face}　/　{r.minutes} min
            </p>
            <p className="report-byline">
              {identity?.author && <><span data-cover-field={d.author}>{identity.author}</span> · </>}
              {date.toLocaleDateString(lang)} · Calcina v{__APP_VERSION__}
            </p>
            {(mechanics || aci) && (
              <p className="report-reinforcement" data-cover-field={t.editor.reinforcement}>
                {rowsOf(reinforcement)
                  .map(
                    ({ face, row }) =>
                      t.editor[face] + (row.material?.type==='gfrp'?' GFRP ':' ') + row.n + 'Ø' + row.diameter_mm + ' (a = ' + row.a_mm + ' mm)',
                  )
                  .join(' · ')}
                {stirrups &&
                  ' · ' +
                    t.editor.stirrups +
                    ' ' + stirrups.legs + 'Ø' +
                    stirrups.diameter_mm +
                    ' / ' +
                    stirrups.spacing_mm +
                    ' mm'}
              </p>
            )}
            {cycle ? <FireSummary metadata={r.metadata} check={aci ?? mechanics} {...{minute,fmt,slab}} /> : <dl className="metrics">
              {metrics.map(metric => (
                <div key={metric.label} className={metric.primary ? 'report-primary' : ''}>
                  <dt>
                    {metric.primary && <span className="report-first">
                      {labels.global} · {first.global === 'shear' ? labels.shear : labels.isotherm500}
                    </span>}
                    <span>{metric.label}</span>
                  </dt>
                  <dd className={metric.failed ? 'exceeded' : ''}>{metric.value}</dd>
                </div>
              ))}
            </dl>}
            {aciProps&&<AciReport {...aciProps} part="summary"/>}
            {!sections.includes('B')&&<Reproduction session={session}/>}
            {!!stale.length&&<p role="alert" className="notice">{lang==='es'?'Comparaciones desactualizadas. Recalcula o excluye los apartados del anexo G.':'Outdated comparisons. Recalculate or exclude Annex G sections.'}</p>}
            {thermalOnly && <p>{copy.notChecked}</p>}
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
                <h2 className="report-checks">
                  {flex || shear ? d.checks : labels.capacity} {labels.at} {minute} min
                  {flex && <small>{mechanics.isotherm500.demand.status === 'checked' &&
                    (mechanics.isotherm500.demand.bending === 'sagging' ? labels.positive : labels.negative)}
                    {shear && ' · ' + labels.shear}</small>}
                </h2>
                <div className="scroll-table report-results" data-simple={rows.length === 3 && !!shear && !!flex}>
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
                          <tr key={row.key} data-method={row.method}
                            className={detail && row === selected ? 'selected' : ''}
                            onClick={() => showDetail(row.key)}>
                            <th>
                              <button aria-pressed={detail && row === selected}>
                                {row.method === 'zones' ? labels.reference : labels[row.method]}{' '}
                                {(rows.length > 3 || cycle) && row.direction ? (row.direction === 'sagging' ? '(+)' : '(−)') : ''}
                              </button>
                            </th>
                            <td data-label={labels.action}>{row.comparison ? fmt(row.comparison.action, cycle ? 3 : 2) + ' ' + row.unit : '—'}</td>
                            <td data-label={labels.capacity}>
                              <b>
                                {row.capacity == null ? labels.unknown : fmt(row.capacity, cycle ? 3 : 2) + ' ' + row.unit}
                              </b>
                            </td>
                            <td data-label="E/R">
                              {ratio == null ? '—' :
                                <span className={ratio > 1 ? 'exceeded' : ''}>{fmt(100 * ratio)}%</span>}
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
                  {rows.map(({ key, comparison: c, method, unit }) =>
                    c && c.capacity !== null && (c.ratio ?? 0) > 1 && <span key={key} className="report-deficit">
                      {copy.overload(method === 'zones' ? labels.reference : labels[method],
                        fmt(Math.abs(c.action) - Math.abs(c.capacity)) + ' ' + unit)}{' '}
                    </span>)}
                  {!cycle && (flex?.rating ? copy.scope('R' + flex.rating) : labels.scope)}
                </p>
                {rows.some(
                  (row) =>
                    row.method !== 'shear' &&
                    row.direction &&
                    mechanics[row.method]?.points[minute][row.direction].status.startsWith('no_'),
                ) && <p className="notice">{d.loss}</p>}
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
            <p className="notice report-scope">
              <b>{d.notice}</b> <span>{t.spallingShort} {mechanics && (cycle ? (lang==='es'?'Se supone anclaje suficiente.':'Adequate anchorage is assumed.') : d.limits)}</span>
            </p>
            {/* Screen-only controls are excluded from the static print snapshot. */}
            <div className="trace-details" lang={ui}>
              <DocumentLanguage lang={ui}>
                {sections.includes('F') && <WorkedLink language={lang} count={count} onClick={goWorked} />}
                {thermalOnly && <ThermalActions {...{ report, update, available, count }} />}
              </DocumentLanguage>
            </div>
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
                  {!cycle && <p>
                    {d.compare} · {labels.failure}{' '}
                    {failure(
                      rows.find((row) => row.method === 'zones' && row.comparison)?.comparison?.failure,
                    )}
                  </p>}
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
                {a==='B'&&<Reproduction session={session}/>}
                {cycle && (a === 'C' || a === 'D' || a === 'E' || a === 'F') && <TemperatureBasis />}
                {aciProps&&a!=='A'&&a!=='B'&&<AciReport {...aciProps} part={a}/>}
                {a === 'A' && <ThermalAnnex {...{ r, report, bars, tracking, seek, fmt }} />}
                {a === 'B' && <ValidationAnnex fire={r.metadata.fire} fmt={fmt} />}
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
          {!stale.length&&!!session.options.include.length&&<ComparisonAnnex session={session} minute={minute}/>}
        </article>
        <div className="report-pages" ref={sheets} />
        {preview && !count && <p role="status">{d.preparing}</p>}
      </div>
    </div>
  )
}
