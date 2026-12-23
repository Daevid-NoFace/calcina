import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { fmt, isSavable, type BuilderState } from './builder'
import { actionUnits, defaultStirrups, fieldLabel, example, faces, appendRow, rowsOf, type Actions, type MechanicalFields, type Reinforcement, type Row } from './reinforcement'
import { Icon } from './Icon'
import { Inspector, useWorkspace } from './Workspace'
import { ActionSummary, Quantity, ThermalButton } from './modeling'
import { useModelText } from './modelText'
import type { ModelDraft } from './modelDraft'

type LocatedRow = ReturnType<typeof rowsOf>[number]
const properties = ['n', 'diameter_mm', 'a_mm'] as const
const invalidCount = (n: number) => !Number.isInteger(n) || n < 0 || n > 0xffffffff

export function FireActions({ actions, update, slab, errorPath }: { slab: boolean; actions: Actions; update: (a: Actions) => void; errorPath: string }) {
  const text = useModelText()
  const t = useT().editor
  const { m_ed_fi_knm: momentUnit, v_ed_fi_kn: shearUnit } = actionUnits(slab)
  const [eta, setEta] = useState(Number.NaN)
  const [moment, setMoment] = useState(Number.NaN)
  const [shear, setShear] = useState(Number.NaN)
  const preview = (v: number) => Number.isFinite(v * eta) ? Number((v * eta).toPrecision(12)) : undefined
  const m = preview(moment), v = preview(shear)
  const ready = eta > 0 && eta <= 1 && (m !== undefined || v !== undefined) && !(shear < 0)
  return <>
    <h2>{text.fireActions}</h2>
    {(['m_ed_fi_knm', 'v_ed_fi_kn'] as const).map(k =>
      <Quantity key={k} label={fieldLabel(k, t, slab)} value={actions[k]} optional invalid={errorPath === 'actions.' + k}
        change={x => update({ ...actions, [k]: Number.isNaN(x) ? undefined : x })} />)}
    <p>{text.noAction} {t.loads}</p>
    <hr />
    <details className="model-helper">
      <summary>{t.helper}<Icon name="down" size={16} /></summary>
      <div className="model-columns">
        <Quantity label={`MEd [${momentUnit}]`} value={moment} optional change={setMoment} />
        <Quantity label={`VEd [${shearUnit}]`} value={shear} optional invalid={shear < 0} change={setShear} />
      </div>
      <Quantity label="0 < ηfi ≤ 1" value={eta} optional invalid={eta <= 0 || eta > 1} change={setEta} />
      <p aria-live="polite">{t.preview} · MEd,fi = {m ?? '—'} {momentUnit} · VEd,fi = {v ?? '—'} {shearUnit}</p>
      <button className="lab-button" disabled={!ready}
        onClick={() => update({ m_ed_fi_knm: m ?? actions.m_ed_fi_knm, v_ed_fi_kn: v ?? actions.v_ed_fi_kn })}>
        <Icon name="check" size={16} />{text.apply}
      </button>
    </details>
  </>
}

export function Materials({ materials, change, errorPath }: {
  materials: NonNullable<MechanicalFields['materials']>
  change: (materials: MechanicalFields['materials']) => void
  errorPath: string
}) {
  const text = useModelText()
  const t = useT().editor
  const numeric = (k: 'f_ck_mpa' | 'f_yk_mpa' | 'max_aggregate_mm', caption?: string) =>
    <Quantity label={t[k]} caption={caption} value={materials[k] ?? { f_ck_mpa: 30, f_yk_mpa: 500, max_aggregate_mm: 20 }[k]}
      invalid={errorPath === 'materials.' + k} change={v => change({ ...materials, [k]: v })} />
  const choices = (k: 'aggregate' | 'steel') => {
    const options = k === 'aggregate' ? ['siliceous', 'calcareous'] as const : ['hot_rolled', 'cold_worked'] as const
    return <label className="model-label">{t[k]}
      <select className="lab-field" value={materials[k] ?? options[0]}
        onChange={event => change({ ...materials, [k]: event.target.value })}>
        {options.map(x => <option key={x} value={x}>{t[x]}</option>)}
      </select>
    </label>
  }
  return <>
    <h2>{text.concrete}</h2>{numeric('f_ck_mpa', text.fck)}{choices('aggregate')}{numeric('max_aggregate_mm')}
    <hr />
    <h2>{text.steel}</h2>{numeric('f_yk_mpa', text.fyk)}{choices('steel')}
  </>
}

function Stirrups({ reinforcement, save, errorPath }: {
  reinforcement: Reinforcement; save: (next: Reinforcement) => void; errorPath: string
}) {
  const t = useT().editor
  const text = useModelText()
  const s = reinforcement.stirrups
  return <section className="model-stirrups">
    <label className="model-check">
      <input type="checkbox" checked={!!s} onChange={event => save({ ...reinforcement, stirrups: event.target.checked ? defaultStirrups : undefined })} />
      {t.stirrups}
    </label>
    {s && <div className="model-columns">
      {(['diameter_mm', 'spacing_mm', 'legs', 'theta_deg', 'cover_mm'] as const).map(k =>
        <Quantity key={k} label={t[k]} value={s[k] ?? defaultStirrups[k]}
          caption={k === 'cover_mm' ? text.cover : k === 'spacing_mm' ? text.spacing : undefined}
          invalid={errorPath === 'reinforcement.stirrups.' + k || (k === 'legs' && invalidCount(s.legs))}
          change={v => save({ ...reinforcement, stirrups: { ...s, [k]: v } })} />)}
    </div>}
  </section>
}

export function MechanicalEditor({ state, update, selected, select, accepts, errorPath, tab, setTab, draft, saveDraft, openElement, thermalReady = true }: {
  state: BuilderState; update: (m: MechanicalFields) => void; selected?: string; select: (id: string) => void
  accepts: (r: Reinforcement) => boolean; errorPath: string; tab: keyof MechanicalFields; setTab: (tab: keyof MechanicalFields) => void
  openElement?: (id: string) => void; draft?: ModelDraft; saveDraft?: () => void; thermalReady?: boolean
}) {
  const t = useT().editor
  const { lang } = useLang()
  const text = useModelText()
  const { area, compact, modelTab, inspectorOpen, setInspectorOpen, problem } = useWorkspace()
  const section = modelTab === 'section'
  const editing = !section && tab === 'reinforcement'
  const slab = state.template === 'slab'
  const [menu, setMenu] = useState(false)
  const [collapsed, setCollapsed] = useState<string>()
  const toolbar = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const bottom = useRef<HTMLElement>(null)
  const m = state.mechanical ?? {}
  const r = m.reinforcement ?? {}
  const rows = rowsOf(r)
  const active = rows.find(row => row.id === selected) ?? rows[0]
  const invalid = rows.find(({ path, row }) => errorPath.startsWith(path) || invalidCount(row.n) ||
    !Number.isFinite(row.a_mm) || !Number.isFinite(row.diameter_mm))
  const target = errorPath.startsWith('materials') || Object.values(m.materials ?? {}).some(Number.isNaN)
    ? 'materials' : errorPath.startsWith('actions') ? 'actions' : 'reinforcement'
  const editRows = (id?: string) => {
    if (id) select(id)
    setCollapsed(undefined)
    setTab('reinforcement')
    setInspectorOpen(!compact)
  }
  const goToField = () => {
    const next = problem ? target : tab
    const inline = compact && next === 'reinforcement' && (problem ? !!invalid : !!active)
    if (invalid) select(invalid.id)
    setCollapsed(undefined)
    setTab(next)
    setInspectorOpen(!inline)
    requestAnimationFrame(() => {
      const root = inline ? bottom.current : panel.current
      const input = root?.querySelector<HTMLInputElement>('input[aria-invalid=true]') ?? root?.querySelector<HTMLInputElement>('input')
      input?.focus()
      if (input?.type === 'number') input.select()
    })
  }
  const onEnter = useEffectEvent(() => {
    if (problem || !section && (tab === 'actions' || editing)) goToField()
  })
  const wasHere = useRef(area === 'model')
  useEffect(() => {
    if (area === 'model' && !wasHere.current) onEnter()
    wasHere.current = area === 'model'
  }, [area])
  useEffect(() => {
    if (area === 'model' && editing) {
      bottom.current?.querySelector<HTMLElement>('[data-selected=true]')?.scrollIntoView({ block: 'nearest' })
    }
  }, [selected, area, editing])
  useEffect(() => {
    if (!menu) return
    const outside = (e: PointerEvent) => { if (!toolbar.current?.contains(e.target as Node)) setMenu(false) }
    document.addEventListener('pointerdown', outside)
    return () => document.removeEventListener('pointerdown', outside)
  }, [menu])
  const [failed, setFailed] = useState<'example' | 'row' | null>(null)
  const save = (reinforcement: Reinforcement) => {
    setFailed(null)
    update({ ...m, reinforcement })
  }
  const add = (source?: Row) => {
    const face = active?.face ?? 'bottom'
    const next = appendRow(m, face, accepts, source)
    if (!next) return setFailed('row')
    save(next)
    editRows(rowsOf(next).filter(x => x.face === face).at(-1)!.id)
  }
  const load = () => {
    const next = example(state, accepts)
    if (!next) return setFailed('example')
    save(next)
    editRows(rowsOf(next)[0].id)
  }

  if (area !== 'model') return null

  const areaText = ({ row }: LocatedRow) => {
    const area = Math.PI * row.diameter_mm ** 2 * row.n / 4
    return Number.isFinite(area) && area > 0 ? area.toLocaleString(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : '—'
  }
  const faceSelector = ({ face, path, i, row }: LocatedRow) =>
    <select aria-label={fieldLabel(path, t)} value={face} onChange={event => {
      const dest = event.target.value as typeof face
      const rest = r[face]!.filter((_, j) => i !== j)
      save({ ...r, [face]: rest, [dest]: [...(r[dest] ?? []), row] })
      setMenu(false)
    }}>{faces.map(f => <option key={f} value={f}>{t[f]} {f === face ? i + 1 : ''}</option>)}</select>

  const fields = ({ face, id, row, path }: LocatedRow, layout: 'table' | 'phone' | 'panel') => {
    const errored = invalid?.id === id
    const badKey = properties.find(k => !Number.isFinite(row[k]) || k === 'n' && invalidCount(row.n) ||
      errorPath === path + '.' + k || (draft?.id === id && row[k] !== draft.row[k])) ?? 'n'
    const captions = { n: text.count, a_mm: layout === 'panel' ? t.axis + ' a' : text.axis, diameter_mm: undefined }
    return properties.map(k => {
      const input = <Quantity key={k} label={fieldLabel(path + '.' + k, t)}
        compact={layout === 'table'} caption={captions[k] ?? t[k].replace(/ \[.*?]$/, '')}
        invalid={errored && badKey === k} value={row[k]} change={value =>
          save({ ...r, [face]: r[face]!.map(other => other === row ? { ...row, [k]: value } : other) })} />
      return layout === 'table' ? <td key={k}>{input}</td> : input
    })
  }
  const previous = draft?.id === invalid?.id ? draft : undefined
  const restore = previous && invalid && accepts(previous.restored)
  const warning = problem && <section className="model-warning">
    <strong role="alert" className="model-error"><Icon name="warning" size={16} />{problem}</strong>
    <p>{thermalReady ? text.draftHelp : t.draft}</p>
    <div className="model-buttons">
      <button className="lab-button" onClick={goToField}>{text.go}</button>
      {restore && <button className="lab-button" onClick={() => { save(previous.restored); select(previous.id) }}>
        {previous.row.n !== invalid.row.n && previous.row.n > 1 ? fmt(text.restoreCount, { n: previous.row.n }) : text.restore}
      </button>}
    </div>
  </section>
  const next = <footer className="model-buttons">
    {problem && saveDraft && <button className="lab-button" disabled={!isSavable(state)} onClick={saveDraft}>
      <Icon name="save" size={16} />{text.saveDraft}
    </button>}
    <ThermalButton short={!!problem} disabled={!thermalReady} />
  </footer>
  const actions = active && <>
    <button className={compact ? '' : 'icon-button'} disabled={!thermalReady} title={t.duplicate} aria-label={t.duplicate}
      onClick={() => { add(active.row); setMenu(false) }}><Icon name="copy" size={16} />{compact && t.duplicate}</button>
    <button className={compact ? 'model-error' : 'icon-button model-error'} title={t.remove} aria-label={t.remove}
      onClick={() => {
        save({ ...r, [active.face]: r[active.face]!.filter(row => row !== active.row) })
        setMenu(false)
      }}><Icon name="trash" size={16} />{compact && t.remove}</button>
  </>
  const addButton = <button disabled={!thermalReady} aria-label={t.add} className={compact && !!active ? 'icon-button' : 'lab-button'} onClick={() => add()}>
    <Icon name="plus" size={16} />{(!compact || !active) && t.add}
  </button>
  const materialButton = (id: string, name: string, frp: boolean) =>
    <button className="model-link" onClick={() => openElement?.(id)}>
      {name && name + ' · '}{frp ? 'GFRP' : lang === 'es' ? 'Acero' : 'Steel'} ›
    </button>
  const stirrups = <Stirrups reinforcement={r} save={save} errorPath={errorPath} />
  const s = r.stirrups
  const showBottom = !section || compact || state.template === 'rect' || slab
  const showWarning = problem && (!inspectorOpen || !compact && section)
  const inlineWarning = showWarning && compact && editing && invalid?.id === active?.id && !!active

  return <>
    {!section && <Inspector>
      <div className="model-panel" ref={panel} key={tab}>
        {editing && <>
          {active && <>
            <h2>{lang === 'es' ? t.row + ' ' + t[active.face].toLowerCase() : t[active.face] + ' ' + t.row.toLowerCase()} {active.i + 1}</h2>
            {materialButton(active.id, 'Material', active.row.material?.type === 'gfrp')}
            <div className="model-columns">{fields(active, 'panel')}</div>
            <div className="model-line"><p>{text.area}</p><strong>{areaText(active)} mm²</strong></div>
            {inspectorOpen && invalid && warning}
            <hr />
          </>}
          {stirrups}
          {s && materialButton('links', t.stirrups, s.material?.type === 'gfrp')}
          <hr />
          <ActionSummary actions={m.actions} slab={slab} />
        </>}
        {tab === 'materials' && <Materials materials={m.materials ?? {}} change={materials => update({ ...m, materials })} errorPath={errorPath} />}
        {tab === 'actions' && <FireActions actions={m.actions ?? {}} update={actions => update({ ...m, actions })} errorPath={errorPath} slab={slab} />}
        {inspectorOpen && (!editing || !invalid) && warning}
        {next}
      </div>
    </Inspector>}
    {showBottom && <section className={'model-bottom' + (editing || !active ? '' : ' is-summary')} ref={bottom}>
      <div className="model-line" ref={toolbar}>
        <h2>{problem && compact ? t.reinforcement + ' · ' + text.draft : t.longitudinal}</h2>
        {active && (editing ? <div className="model-tools">
          {addButton}
          {!compact ? actions : <>
            <button className="icon-button" aria-label={text.rowMenu} aria-expanded={menu} onClick={() => setMenu(!menu)}>
              <Icon name="more" />
            </button>
            {menu && <div className="app-menu" onKeyDown={event => {
              if (event.key === 'Escape') { setMenu(false); toolbar.current?.querySelector<HTMLButtonElement>('[aria-expanded]')?.focus() }
            }}>
              <div>{t.face}{faceSelector(active)}</div>{actions}
            </div>}
          </>}
        </div> : <button className="model-link" onClick={() => editRows()}>{text.editRows}</button>)}
      </div>
      {failed === 'row' && <p role="alert" className="model-error">{t.rowNoFit}</p>}
      {!active ? <div className="model-empty">
        <h3>{text.sectionEmpty}</h3>
        <p>{thermalReady ? text.empty : t.empty}</p>
        <div className="model-buttons">
          <button className="lab-button lab-primary" disabled={!thermalReady} onClick={load}><Icon name="layers" size={16} />{text.load}</button>
          {addButton}
        </div>
        {failed === 'example' && <p role="alert" className="model-error">{t.noFit}</p>}
      </div> : editing && !compact ? <>
        <div className="model-table">
          <table>
            <thead><tr>{[text.faceRow, text.count, 'Ø (mm)', 'a (mm)', 'A (mm²)', 'Material'].map(h => <th key={h}>{h}</th>)}</tr></thead>
            <tbody>{rows.map(item =>
              <tr key={item.id} data-selected={active.id === item.id} data-error={invalid?.id === item.id}
                onClick={() => select(item.id)} onFocus={() => select(item.id)}>
                <td>{faceSelector(item)}</td>{fields(item, 'table')}<td>{areaText(item)}</td><td>{materialButton(item.id, '', item.row.material?.type === 'gfrp')}</td>
              </tr>)}</tbody>
          </table>
        </div>
        <p>{text.axisHint}</p>
      </> : <div className="model-list">
        {rows.map(item => {
          const { id, row, face, i } = item
          const opened = editing && active.id === id && collapsed !== id
          return <div key={id} data-selected={opened} data-error={invalid?.id === id}>
            <button aria-expanded={editing ? opened : undefined} onClick={() => {
              if (opened) setCollapsed(id)
              else editRows(id)
            }}>
              <span>{t[face]} {i + 1}</span>
              <span>{Number.isFinite(row.n) ? row.n : '—'} × Ø{Number.isFinite(row.diameter_mm) ? row.diameter_mm : '—'}</span>
              {!compact && <span>a = {Number.isFinite(row.a_mm) ? row.a_mm : '—'} mm</span>}
              <span>{invalid?.id === id ? text.draft : areaText(item) + ' mm²'}</span>
              <Icon name={opened ? 'down' : 'right'} size={16} />
            </button>
            {opened && <div className="model-inline">{fields(item, 'phone')}</div>}
            {opened && materialButton(id, 'Material', row.material?.type === 'gfrp')}
            {inlineWarning && id === active.id && warning}
          </div>
        })}
      </div>}
      {showWarning && !inlineWarning && warning}
      {compact && editing && <div className="model-stirrup-link">
        <label className="model-check">
          <input type="checkbox" checked={!!s} onChange={event => save({ ...r, stirrups: event.target.checked ? defaultStirrups : undefined })} />
          {t.stirrups}
        </label>
        <button aria-label={text.editStirrups} onClick={() => {
          if (s && openElement) return openElement('links')
          setInspectorOpen(true)
          requestAnimationFrame(() => panel.current?.querySelector<HTMLInputElement>('.model-stirrups input')?.focus())
        }}>
          {s && 'Ø' + s.diameter_mm + ' / ' + s.spacing_mm + ' mm · ' + s.legs + ' ' + t.legs.toLowerCase()}
          <Icon name="right" size={16} />
        </button>
      </div>}
      {(compact || !inspectorOpen) && next}
    </section>}
    {!showBottom && showWarning && warning}
  </>
}
