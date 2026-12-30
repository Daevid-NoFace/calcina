import { useLang, useT } from './i18n'
import { Icon } from './Icon'
import { useWorkspace } from './Workspace'
import { actionUnits, type Actions } from './reinforcement'
import { useModelText } from './modelText'
import './modeling.css'

/** Clip the sliding panel without resizing its scrollable contents. */
export function ModelTray({ children, className = '', ref }: {
  children: React.ReactNode; className?: string; ref?: React.Ref<HTMLElement>
}) {
  return <div className="model-tray">
    <div><section ref={ref} className={'model-bottom ' + className}>{children}</section></div>
  </div>
}

export function ThermalButton({ short, disabled }: { short?: boolean; disabled?: boolean }) {
  const { navigate } = useWorkspace()
  const labels = useModelText()
  return <button className="lab-button lab-primary" disabled={disabled} onClick={() => navigate('thermal')}>
    <Icon name="thermal" size={16} />{short ? labels.thermalShort : labels.thermal}
  </button>
}

export function ActionSummary({ actions, slab, sidebar }: { actions?: Actions; slab: boolean; sidebar?: boolean }) {
  const { setNavOpen, setInspectorOpen, setModelTab } = useWorkspace()
  const { lang } = useLang()
  const text = useModelText()
  const units = actionUnits(slab)
  const value = (key: keyof Actions) => {
    const n = actions?.[key]
    return n == null ? '—' : n.toLocaleString(lang, { maximumSignificantDigits: 12 }) + ' ' + units[key]
  }
  const edit = <button className="model-link" aria-label={text.editActions} onClick={() => {
    if (sidebar && window.matchMedia('(max-width: 1139px)').matches) setNavOpen(false)
    setModelTab('actions')
    setInspectorOpen(true)
  }}>{sidebar ? text.editActions : text.edit}</button>
  return <section className="model-summary">
    <div className="model-line"><h3>{text.fireActions}</h3>{!sidebar && edit}</div>
    <dl>
      <div><dt>{sidebar ? 'MEd,fi' : text.moment}</dt><dd>{value('m_ed_fi_knm')}</dd></div>
      <div><dt>{sidebar ? 'VEd,fi' : text.shear}</dt><dd>{value('v_ed_fi_kn')}</dd></div>
    </dl>
    {sidebar && edit}
  </section>
}

export function Quantity({ label, caption, value, change, invalid, compact, optional }: {
  label: string; caption?: string; value?: number; change: (v: number) => void; invalid?: boolean; compact?: boolean; optional?: boolean
}) {
  const t = useT().editor
  const open = label.endsWith(']') ? label.lastIndexOf('[') : -1
  const unit = open >= 0 ? label.slice(open + 1, -1) : undefined
  const name = open > 0 && label[open - 1] === ' ' ? label.slice(0, open - 1) : label
  const bad = invalid || (!optional && !Number.isFinite(value))
  return <label className="model-label">
    {!compact && (caption ?? name)}
    <span className="model-number">
      <input type="number" step="any" inputMode={label.endsWith(t.n) || label === t.legs ? 'numeric' : 'decimal'}
        aria-label={label} aria-invalid={bad} value={Number.isFinite(value) ? value : ''}
        placeholder={optional ? '—' : undefined} onChange={event => change(event.currentTarget.valueAsNumber)} />
      {!compact && unit && <span>{unit}</span>}
    </span>
  </label>
}
