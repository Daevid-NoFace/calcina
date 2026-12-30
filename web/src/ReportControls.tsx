import { useLang, useT } from './i18n'
import { Icon } from './Icon'
import type { Report } from './report'
import { ReportInspector } from './ReportInspector'
import { ReportSettings, type Settings } from './ReportSettings'
import { languageNames, useReportLabels } from './reportLabels'
import type { Format } from './reportData'
import { ActionSlot, Inspector, Segmented, SidebarSlot, ToolbarSlot, useWorkspace } from './Workspace'
import type { ComponentProps } from 'react'

type Section = Report['annexes'][number] | 'summary' | 'history'

type Controls = Settings & {
  extra: React.ReactNode
  hasG:boolean
  frp:boolean
  available: Report['annexes']
  sections: Section[]
  active: string
  count: number
  preview: boolean
  changeView: (preview: boolean) => void
  detail: boolean
  setDetail: (show: boolean) => void
  inspection: Omit<ComponentProps<typeof ReportInspector>, 'fmt' | 'annexes'>
}

export function ReportControls({
  extra,hasG,frp,report, update, available, sections, active, count, preview, changeView, detail, setDetail, inspection,
}: Controls) {
  const t = useT()
  const { lang } = useLang()
  const d = t.report
  const labels = useReportLabels()
  const { navigate, compact, setNavOpen } = useWorkspace()
  const fmt: Format = (v, digits = 2) =>
    v == null ? '—' : v.toLocaleString(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits })
  const title = d.detail + ' · ' + report.minute + ' min'
  const toggle = detail ? labels.configure : title
  return <>
    <SidebarSlot>
      <nav aria-label={labels.index} className="review-index">
        <h2>{labels.index}</h2>
        {sections.map(id => <button key={id} aria-current={active === id ? 'location' : undefined}
          onClick={() => {
            if (matchMedia('(max-width: 1139px)').matches) setNavOpen(false)
            inspection.jump(id)
          }}>
          {id.length === 1 ? <span>{id}</span> : <Icon name={id === 'summary' ? 'report' : 'resistance'} size={15} />}
          {id === 'history' && !inspection.selected ? d.notes : d[id]}
        </button>)}
        {hasG&&<button aria-current={active==='G'?'location':undefined} onClick={()=>{setNavOpen(false);inspection.jump('G')}}><span>G</span>{t.editor.comparison}</button>}
        <button className="review-back"  onClick={() => navigate('resistance')}><Icon name="back" size={16} />{labels.back}</button>
      </nav>
    </SidebarSlot>
    <ToolbarSlot>
      <Segmented label={t.shell.views} value={preview ? 'a4' : 'continuous'}
        options={[{ value: 'continuous', label: d.continuous, icon: 'overview' }, { value: 'a4', label: d.preview, icon: 'report' }]}
        onChange={view => changeView(view === 'a4')} />
    </ToolbarSlot>
    {compact && <ActionSlot>
      <button className="icon-button" disabled={!count} title={d.print} aria-label={d.print} onClick={() => window.print()}>
        <Icon name="print" />
      </button>
    </ActionSlot>}
    <Inspector>
      <div className="report-inspector">
        <header>
          <h2>{detail ? title : labels.configure}</h2>
          {!frp&&<button title={toggle} aria-label={toggle} onClick={() => setDetail(!detail)}>
            {detail ? <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor"
              strokeWidth="1.7" strokeLinecap="round"><path d="M3 5h18M3 12h18M3 19h18M15 2v6M8 9v6M15 16v6" /></svg>
              : <Icon name="overview" />}
          </button>}
        </header>
        {detail && !frp ? <ReportInspector {...inspection} fmt={fmt} annexes={sections} />
          : <ReportSettings parametric={!!inspection.r.metadata.annex_a} {...{ report, update, available, frp }} />}
        {extra}
        <footer>
          <div aria-live="polite">
            <span>{count ? labels.pages(count) + ' · A4' : d.preparing}</span>
            <span>{languageNames[report.language]}</span>
          </div>
          <button className="lab-button lab-primary" disabled={!count} onClick={() => window.print()}>
            <Icon name="print" />{d.print}
          </button>
        </footer>
      </div>
    </Inspector>
  </>
}

export function WorkedLink({ language, count, onClick }: { language: Report['language']; count: number; onClick: () => void }) {
  const labels = useReportLabels()
  const t = useT()
  return <div className="report-worked">
    <span>{languageNames[language]} · {count ? labels.pages(count) : t.report.preparing}</span>
    <button className="lab-button" onClick={onClick} disabled={!count}><Icon name="back" size={16} />{labels.worked}</button>
  </div>
}

export function PageButtons({ page, count, go }: { page: number; count: number; go: (index: number) => void }) {
  const labels = useReportLabels()
  return <div className="review-pager">
    <button className="icon-button" aria-label={labels.previous} disabled={page === 0} onClick={() => go(page - 1)}>
      <Icon name="right" />
    </button>
    <button className="icon-button" aria-label={labels.next} disabled={page + 1 >= count} onClick={() => go(page + 1)}>
      <Icon name="right" />
    </button>
  </div>
}
