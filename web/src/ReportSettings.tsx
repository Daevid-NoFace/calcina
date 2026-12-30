import { useRef } from 'react'
import { useT } from './i18n'
import { Icon } from './Icon'
import type { Report } from './report'
import { languageNames, toggleAnnex, toggleMethod, useReportLabels, workedMethods } from './reportLabels'
import { Segmented, useWorkspace } from './Workspace'

export type Settings = { parametric?: boolean; frp?:boolean; report: Report; update: (next: Report) => void }

export function AnnexSettings({ parametric, frp, report, update, available }: Settings & { available: Report['annexes'] }) {
  const t = useT()
  const labels = useReportLabels()
  return <>
    <fieldset className="report-options">
      <legend>{labels.annexes}</legend>
      {available.map(key => <label key={key}>
        <input type="checkbox" checked={report.annexes.includes(key)} onChange={() => update(toggleAnnex(report, key))} />
        {key} · {t.report[key]}{frp && key === 'C' && ' · Tg'}
      </label>)}
    </fieldset>
    {!frp && available.includes('F') && report.annexes.includes('F') &&
      <fieldset className="report-options">
        <legend>{labels.methods}</legend>
        {workedMethods.filter(m => !parametric || m !== 'zones').map(method => <label key={method}>
          <input type="checkbox" checked={report.methods.includes(method)} onChange={() => update(toggleMethod(report, method))} />
          {{ isotherm500: t.results.iso, zones: labels.zones, shear: t.results.shear }[method]}
        </label>)}
      </fieldset>}
  </>
}

export function ReportSettings({ parametric, frp, report, update, available }: Settings & { available: Report['annexes'] }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const t = useT()
  const d = t.report
  const labels = useReportLabels()
  return <div className="report-settings">
    <div>
      <p>{d.language}</p>
      <Segmented label={d.language} value={report.language} onChange={language => update({ ...report, language })}
        options={[{ value: 'es', label: languageNames.es }, { value: 'en', label: languageNames.en }]} />
    </div>
    {available.includes('D') && <div>
      <p>{t.results.direction}</p>
      <Segmented label={t.results.direction} value={report.directions} onChange={directions => update({ ...report, directions })}
        options={[{ value: 'auto', label: t.results.auto }, { value: 'both', label: t.results.both }]} />
    </div>}
    <AnnexSettings {...{ parametric, frp, report, update, available }} />
    {!available.includes('C') && <p>{labels.unavailable}</p>}
    <button className="report-identity" onClick={() => dialog.current?.showModal()}>
      {labels.identity}<Icon name="right" size={15} />
    </button>
    <dialog ref={dialog} className="report-fields" aria-label={labels.identity}>
      <form method="dialog">
        <h2>{labels.identity}</h2>
        <p>{d.privacy}</p>
        {(['project', 'element', 'author', 'notes'] as const).map(key => {
          const Field = key === 'notes' ? 'textarea' : 'input'
          return <label className="lab-label" key={key}>
            {d[key]}
            <Field className="lab-field" value={report.identity?.[key] ?? ''}
              onChange={e => update({ ...report, identity: { ...report.identity, [key]: e.target.value } })} />
          </label>
        })}
        <button type="submit" className="lab-button lab-primary">{d.done}</button>
      </form>
    </dialog>
  </div>
}

export function ThermalActions({ frp, report, update, available, count }: Settings & { available: Report['annexes']; count: number }) {
  const labels = useReportLabels()
  const { navigate, problem, setModelTab, compact } = useWorkspace()
  return <div className="report-thermal">
    <div className={problem ? 'invalid' : ''}>
      <Icon name={problem ? 'warning' : 'layers'} />
      <div><strong>{problem || labels.noBars}</strong><p>{labels.thermal}</p></div>
    </div>
    <button className="lab-button report-correct" onClick={() => { setModelTab('reinforcement'); navigate('model') }}>
      <Icon name={problem ? 'back' : 'plus'} />{problem ? labels.correct : labels.add}
    </button>
    {compact && <>
      <AnnexSettings {...{ frp, report, update, available }} />
      <p>{labels.unavailable}</p>
      <button className="lab-button lab-primary" disabled={!count} onClick={() => window.print()}>{labels.print}</button>
    </>}
  </div>
}
