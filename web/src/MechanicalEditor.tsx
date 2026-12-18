import { useState } from 'react'
import { useT } from './i18n'
import type { BuilderState } from './builder'
import { actionUnits, defaultStirrups, fieldLabel, example, faces, identified, rowsOf, type Actions, type MechanicalFields, type Reinforcement, type Row } from './reinforcement'

const grid = 'grid grid-cols-1 gap-4 sm:grid-cols-2'

function Numeric({ label, value, change, compact, invalid }: {
  label: string; value?: number; change: (v: number) => void; compact?: boolean; invalid?: boolean
}) {
  const input = <input type="number" step="any" className="lab-field" aria-label={label}
    aria-invalid={invalid || Number.isNaN(value)} value={Number.isFinite(value) ? value : ''}
    onChange={e => change(e.currentTarget.valueAsNumber)} />
  return compact ? input : <label className="lab-label">{label}{input}</label>
}

function FireActions({ actions, update, slab }: { slab: boolean; actions: Actions; update: (a: Actions) => void }) {
  const t = useT().editor
  const { m_ed_fi_knm: momentUnit, v_ed_fi_kn: shearUnit } = actionUnits(slab)
  const [eta, setEta] = useState(Number.NaN)
  const [moment, setMoment] = useState(Number.NaN)
  const [shear, setShear] = useState(Number.NaN)
  const preview = (v: number) => Number.isFinite(v * eta) ? Number((v * eta).toPrecision(12)) : undefined
  const m = preview(moment), v = preview(shear)
  const ready = eta > 0 && eta <= 1 && (m !== undefined || v !== undefined) && !(shear < 0)
  return <>
    <p className="mb-4 text-slate-600">{t.loads}</p>
    <div className={grid}>
      {(['m_ed_fi_knm', 'v_ed_fi_kn'] as const).map(k =>
        <Numeric key={k} label={fieldLabel(k, t, slab)} value={actions[k]} change={x => update({ ...actions, [k]: Number.isNaN(x) ? undefined : x })} />)}
    </div>
    <details className="mt-4 rounded-lg border border-slate-200 p-4">
      <summary className="cursor-pointer font-semibold text-accent">{t.helper}</summary>
      <div className={grid + ' mt-4'}>
        <Numeric label={`MEd [${momentUnit}]`} value={moment} change={setMoment} />
        <Numeric label={`VEd [${shearUnit}]`} value={shear} change={setShear} />
        <Numeric label="0 < ηfi ≤ 1" value={eta} change={setEta} />
      </div>
      <p className="my-4">{t.preview} · MEd,fi = {m ?? '—'} {momentUnit} · VEd,fi = {v ?? '—'} {shearUnit}</p>
      <button className="lab-button lab-primary" disabled={!ready}
        onClick={() => update({ m_ed_fi_knm: m ?? actions.m_ed_fi_knm, v_ed_fi_kn: v ?? actions.v_ed_fi_kn })}>{t.apply}</button>
    </details>
  </>
}

export function MechanicalEditor({ state, update, selected, select, accepts, errorPath, tab, setTab }: {
  state: BuilderState; update: (m: MechanicalFields) => void; selected: string; select: (id: string) => void
  accepts: (r: Reinforcement) => boolean; errorPath: string; tab: keyof MechanicalFields; setTab: (tab: keyof MechanicalFields) => void
}) {
  const t = useT().editor
  const m = state.mechanical ?? {}
  const r = m.reinforcement ?? {}
  const materials = m.materials ?? {}
  const rows = rowsOf(r)
  const [failed, setFailed] = useState(false)
  const save = (reinforcement: Reinforcement) => {
    setFailed(false)
    update({ ...m, reinforcement })
  }
  const add = (source?: Row) => {
    const row = source ?? { n: 3, diameter_mm: 16, a_mm: 40 }
    const face = rows.find(x => x.id === selected)?.face ?? 'bottom'
    const next = identified({ ...r, [face]: [...(r[face] ?? []), { n: row.n, diameter_mm: row.diameter_mm, a_mm: row.a_mm }] })
    save(next)
    select(rowsOf(next).filter(x => x.face === face).at(-1)!.id)
  }
  const load = () => {
    const next = example(state, accepts)
    if (!next) return setFailed(true)
    save(next)
    select(rowsOf(next)[0].id)
  }
  const s = r.stirrups
  return <section className="min-w-0 flex-1 self-start rounded-xl border border-slate-200 bg-white p-4 sm:p-6">
    <div className="mb-5 flex flex-wrap gap-2">
      {(['reinforcement', 'materials', 'actions'] as const).map(k =>
        <button key={k} className="lab-button" aria-pressed={tab === k} onClick={() => setTab(k)}>{t[k]}</button>)}
    </div>
    {tab === 'reinforcement' && <>
      <h2 className="text-base font-semibold">{t.longitudinal}</h2>
      {!rows.length ? <div className="my-4 rounded-lg bg-slate-50 p-4">
        <p className="mb-3 text-slate-600">{t.empty}</p>
        <button className="lab-button lab-primary" onClick={load}>{t.example}</button>
        {failed && <p role="alert" className="mt-2 text-danger">{t.noFit}</p>}
      </div> : <>
        <p className="my-3 text-sm text-slate-600">{t.auto}</p>
        <div className="overflow-x-auto">
          <table className="w-full min-w-[420px] text-left text-xs">
            <thead className="text-slate-600"><tr>{[t.face, 'n', 'Ø [mm]', 'a [mm]', 'Aₛ [mm²]'].map(h => <th className="px-2 py-2" key={h}>{h}</th>)}</tr></thead>
            <tbody>{rows.map(({ face, row, id, i, path }) => {
              const bad = errorPath.startsWith(path)
              const rest = (r[face] ?? []).filter((_, j) => j !== i)
              const area = Math.PI * row.diameter_mm ** 2 * row.n / 4
              return <tr key={id} onClick={() => select(id)} onFocus={() => select(id)}
                className={bad ? 'bg-red-50' : selected === id ? 'bg-blue-50' : ''}>
                <td className="w-32 p-1"><select className="lab-field" aria-label={fieldLabel(path, t)} value={face}
                  onChange={e => {
                    const dest = e.target.value as typeof face
                    save({ ...r, [face]: rest, [dest]: [...(r[dest] ?? []), row] })
                  }}>{faces.map(f => <option key={f} value={f}>{t[f]} {f === face ? i + 1 : ''}</option>)}</select></td>
                {(['n', 'diameter_mm', 'a_mm'] as const).map(k => <td key={k} className="p-1">
                  <Numeric compact invalid={bad} label={fieldLabel(path + '.' + k, t)} value={row[k]}
                    change={v => save({ ...r, [face]: r[face]!.map(other => other === row ? { ...row, [k]: v } : other) })} />
                </td>)}
                <td className="px-2">{Number.isFinite(area) && area > 0 ? area.toFixed(1) : '—'}</td>
              </tr>
            })}</tbody>
          </table>
        </div>
      </>}
      <div className="mt-3 flex flex-wrap gap-2">
        <button className="lab-button" onClick={() => add()}>＋ {t.add}</button>
        {rows.filter(x => x.id === selected).map(({ row, face, id }) =>
          <div className="contents" key={id}>
            <button className="lab-button" onClick={() => add(row)}>{t.duplicate}</button>
            <button className="lab-button text-danger" onClick={() => save({ ...r, [face]: r[face]!.filter(x => x !== row) })}>{t.remove}</button>
          </div>)}
      </div>
      <label className="my-5 flex items-center gap-2 border-t border-slate-200 pt-4 font-semibold">
        <input type="checkbox" className="size-4 accent-accent" checked={!!s}
          onChange={e => save({ ...r, stirrups: e.target.checked ? defaultStirrups : undefined })} />{t.stirrups}
      </label>
      {s && <div className={grid}>
        {(['diameter_mm', 'spacing_mm', 'legs', 'cover_mm', 'theta_deg'] as const).map(k =>
          <Numeric key={k} label={t[k]} value={s[k] ?? defaultStirrups[k]} invalid={errorPath === 'reinforcement.stirrups.' + k}
            change={v => save({ ...r, stirrups: { ...s, [k]: v } })} />)}
      </div>}
    </>}
    {tab === 'materials' && <div className={grid}>
      {(['f_ck_mpa', 'max_aggregate_mm', 'f_yk_mpa'] as const).map(k =>
        <Numeric key={k} label={t[k]} value={materials[k] ?? { f_ck_mpa: 30, f_yk_mpa: 500, max_aggregate_mm: 20 }[k]}
          invalid={errorPath === 'materials.' + k} change={v => update({ ...m, materials: { ...materials, [k]: v } })} />)}
      {(['aggregate', 'steel'] as const).map(k => {
        const choices = k === 'aggregate' ? ['siliceous', 'calcareous'] as const : ['hot_rolled', 'cold_worked'] as const
        return <label className="lab-label" key={k}>{t[k]}
          <select className="lab-field" value={materials[k] ?? choices[0]}
            onChange={e => update({ ...m, materials: { ...materials, [k]: e.target.value } })}>
            {choices.map(x => <option key={x} value={x}>{t[x]}</option>)}
          </select>
        </label>
      })}
    </div>}
    {tab === 'actions' && <FireActions slab={state.template === 'slab'} actions={m.actions ?? {}} update={actions => update({ ...m, actions })} />}
  </section>
}
