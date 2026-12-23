import { useEffect, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { rowPrefill, sharedProperties, type Gfrp, type Material } from './projectV3'
import { rowsOf, type Reinforcement, type Row, type Stirrups } from './reinforcement'
import './gfrp.css'

type Props = {
  layout: Reinforcement
  target: string
  change: (id: string) => void
  validate: (next: Reinforcement) => string | null
  save: (next: Reinforcement) => void
  close: () => void
}

const blank = (): Gfrp => ({ type: 'gfrp', f_fu_mpa: NaN, e_f_mpa: NaN, model: 'bisby' })

export function ElementEditor({ layout, target, change, validate, save, close }: Props) {
  const { lang } = useLang()
  const es = lang === 'es'
  const t = useT().editor
  const rows = rowsOf(layout)
  const current = rows.find(x => x.id === target)
  const elements = rows.map(x => ({ id: x.id, label: t[x.face] + ' ' + (x.i + 1), material: x.row.material }))
  if (layout.stirrups) elements.push({ id: 'links', label: t.stirrups, material: layout.stirrups.material })
  const sources = elements.filter(x => x.id !== target && x.material?.type === 'gfrp')
  const original = current?.row ?? layout.stirrups!
  const [geometry, setGeometry] = useState<Row | Stirrups>(original)
  const [useFrp, setFrp] = useState(original.material?.type === 'gfrp')
  const [frp, setMaterial] = useState<Gfrp>(() => original.material?.type === 'gfrp' ? original.material :
    (current && rowPrefill(layout)) || blank())
  const [bend, setBend] = useState(current ? undefined : layout.stirrups?.f_fb_mpa)
  const [error, setError] = useState('')
  const [pending, setPending] = useState('')
  const [touched, setTouched] = useState<string[]>([])
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const node = dialog.current!
    node.showModal()
    return () => node.close()
  }, [])
  const material: Material = useFrp ? frp : { type: 'steel' }
  const dirty = JSON.stringify([geometry, material, useFrp ? bend : undefined]) !==
    JSON.stringify([original, original.material ?? { type: 'steel' }, current ? undefined : layout.stirrups?.f_fb_mpa])
  const apply = () => {
    const form = dialog.current!.querySelector('form')!
    if (!form.reportValidity()) return
    const next = { ...layout }
    if ('n' in geometry && current) {
      next[current.face] = layout[current.face]!.map(row => row === original ? { ...geometry, material } : row)
    } else if ('legs' in geometry) {
      next.stirrups = { ...geometry, material, f_fb_mpa: useFrp ? bend : undefined }
    }
    const problem = validate(next)
    if (problem) return setError(problem)
    save(next)
    if (pending) change(pending)
    else close()
  }
  const field = (label: string, value: number | undefined, update: (v: number) => void,
    optional = false, min = 0.000001, max?: number, integer = false) => {
    const invalid = value == null ? !optional : !Number.isFinite(value) || value < min ||
      (max != null && value > max) || (integer && !Number.isInteger(value))
    return <label className="model-label" key={label}>{label}
      <input className="lab-field" type="number" step={integer ? 1 : 'any'} min={Number.isFinite(min) ? min : undefined} max={Number.isFinite(max) ? max : undefined}
        required={!optional} value={value != null && Number.isFinite(value) ? value : ''}
        aria-invalid={touched.includes(label) && invalid}
        onBlur={() => setTouched(old => old.includes(label) ? old : [...old, label])}
        onChange={e => update(e.currentTarget.valueAsNumber)} />
      {touched.includes(label) && invalid && <span className="model-error">{es ? 'Revisa el valor' : 'Check value'}</span>}
    </label>
  }
  const keys = 'n' in geometry ? ['n','diameter_mm','a_mm'] as const :
    ['diameter_mm','spacing_mm','legs','cover_mm','theta_deg'] as const
  const cancel = es ? 'Cancelar' : 'Cancel'
  return <dialog className="element-sheet" ref={dialog} onCancel={e => { e.preventDefault(); close() }} aria-label={t.reinforcement}>
    <form onSubmit={e => { e.preventDefault(); apply() }} onChange={() => setError('')}>
      <label className="model-label">{t.reinforcement}
        <select className="lab-field" value={target} onChange={e => dirty ? setPending(e.target.value) : change(e.target.value)}>
          {elements.map(x => <option key={x.id} value={x.id}>{x.label}</option>)}
        </select>
      </label>
      {pending && <section role="alert">
        <p>{es ? '¿Aplicar los cambios antes de cambiar de elemento?' : 'Apply changes before switching elements?'}</p>
        <div className="model-buttons">
          <button type="submit" className="lab-button lab-primary">{es ? 'Aplicar' : 'Apply'}</button>
          <button type="button" className="lab-button" onClick={() => change(pending)}>{es ? 'Descartar' : 'Discard'}</button>
          <button type="button" className="model-link" onClick={() => setPending('')}>{es ? 'Seguir editando' : 'Keep editing'}</button>
        </div>
      </section>}
      <div className="model-columns">{keys.map(k =>
        field(t[k], Reflect.get(geometry, k) ?? (k === 'theta_deg' ? 45 : undefined),
          v => setGeometry({ ...geometry, [k]: v }), false, k === 'cover_mm' ? 0 : k === 'n' || k === 'legs' ? 1 : 0.000001,
          undefined, k === 'n' || k === 'legs'))}</div>
      <label className="model-label">Material
        <select className="lab-field" value={useFrp ? 'gfrp' : 'steel'} onChange={e => setFrp(e.target.value === 'gfrp')}>
          <option value="steel">{es ? 'Acero' : 'Steel'}</option><option value="gfrp">GFRP</option>
        </select>
      </label>
      {useFrp && <>
        {!!sources.length && <label className="model-label">{es ? 'Copiar propiedades de…' : 'Copy properties from…'}
          <select className="lab-field" value="" onChange={e => {
            const source = sources.find(x => x.id === e.target.value)
            if (!source || source.material?.type !== 'gfrp') return setMaterial(blank())
            setMaterial(current && source.id !== 'links' ? { ...source.material } :
              { ...sharedProperties(source.material), t_g_c: frp.t_g_c })
          }}>
            <option value="" disabled>—</option>
            <option value="new">{es ? 'Valores nuevos' : 'New values'}</option>
            {sources.map(x => <option key={x.id} value={x.id}>{x.label}</option>)}
          </select>
        </label>}
        <strong>{es ? 'Propiedades a 20 °C' : 'Properties at 20 °C'}</strong>
        <div className="model-columns">
          {field('f_fu [MPa]', frp.f_fu_mpa, v => setMaterial({ ...frp, f_fu_mpa: v }))}
          {field('E_f [GPa]', frp.e_f_mpa / 1000, v => setMaterial({ ...frp, e_f_mpa: v * 1000 }))}
        </div>
        <label className="model-label">{es ? 'Modelo de reducción' : 'Reduction model'}
          <select className="lab-field" value={frp.model ?? 'bisby'} onChange={e => setMaterial({ ...frp, model: e.target.value === 'saafi' ? 'saafi' : 'bisby' })}>
            <option value="bisby">Bisby</option><option value="saafi">Saafi</option>
          </select>
        </label>
        {current ? field('Tg [°C]', frp.t_g_c, v => setMaterial({ ...frp, t_g_c: Number.isNaN(v) ? undefined : v }), true, -Infinity)
          : field('f_fb [MPa]', bend, v => setBend(Number.isNaN(v) ? undefined : v), true, 0.000001, frp.f_fu_mpa)}
        {!current && bend == null && <p role="status">{es ? 'Sin resistencia de doblado, el cortante queda sin evaluar.' : 'Shear requires the bend strength.'}</p>}
      </>}
      {error && <p role="alert" className="model-error">{error}</p>}
      {!pending && <footer className="model-buttons">
        <button type="button" className="lab-button" onClick={close}>{cancel}</button>
        <button type="submit" className="lab-button lab-primary">{es ? 'Aplicar' : 'Apply'}</button>
      </footer>}
    </form>
  </dialog>
}
