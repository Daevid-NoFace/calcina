import { useState } from 'react'
import { useLang, useT } from './i18n'
import { FireActions, Materials } from './MechanicalEditor'
import { ElementEditor } from './ElementEditor'
import { defaultStirrups, faces, appendRow, rowsOf, type MechanicalFields, type Reinforcement } from './reinforcement'
import type { BuilderState } from './builder'

type Props = {
  draft: BuilderState
  change: (draft: BuilderState) => void
  validate: (draft: BuilderState) => string | null
  apply: () => void
  cancel: () => void
}

export function VariantEditor({ draft, change, validate, apply, cancel }: Props) {
  const [noFit, setNoFit] = useState(false)
  const [target, setTarget] = useState('')
  const t = useT().editor
  const es = useLang().lang === 'es'
  const m = draft.mechanical ?? {}
  const r = m.reinforcement ?? {}
  const update = (patch: MechanicalFields) => change({ ...draft, mechanical: { ...m, ...patch } })
  const save = (reinforcement: Reinforcement) => {
    setNoFit(false)
    update({ reinforcement })
  }
  const error = validate(draft)
  return (
    <section className="compare-edit">
      <strong>
        {es
          ? 'B · Vista previa. Los resultados corresponden a la última configuración aplicada.'
          : 'B · Preview. Results reflect the last applied settings.'}
      </strong>
      <div className="compare-tools">
        {rowsOf(r).map((x) => (
          <div key={x.id}>
            <button className="lab-button" onClick={() => setTarget(x.id)}>
              {t[x.face]} {x.i + 1} · {x.row.n} Ø{x.row.diameter_mm} · {x.row.a_mm} mm
            </button>
            <button
              className="model-link"
              aria-label={t.remove + ' ' + t[x.face] + ' ' + (x.i + 1)}
              onClick={() => save({ ...r, [x.face]: r[x.face]!.filter((v) => v !== x.row) })}
            >
              ×
            </button>
          </div>
        ))}
        {faces.map((face) => (
          <button
            key={face}
            className="model-link"
            onClick={() => {
              const next = appendRow(m, face, candidate =>
                !validate({ ...draft, mechanical: { ...m, reinforcement: candidate } }),
                undefined, { n: 2, diameter_mm: 12 })
              if (!next) return setNoFit(true)
              save(next)
            }}
          >
            + {t[face]}
          </button>
        ))}
        <label className="model-check">
          <input
            type="checkbox"
            checked={!!r.stirrups}
            onChange={(e) => save({ ...r, stirrups: e.target.checked ? defaultStirrups : undefined })}
          />
          {t.stirrups}
        </label>
        {r.stirrups && (
          <button className="lab-button" onClick={() => setTarget('links')}>
            {t.stirrups} · Ø{r.stirrups.diameter_mm}
          </button>
        )}
      </div>
      {noFit && <p role="alert" className="model-error">{t.rowNoFit}</p>}
      {target && (
        <ElementEditor
          key={target}
          layout={r}
          target={target}
          change={setTarget}
          close={() => setTarget('')}
          save={save}
          validate={() => null}
        />
      )}
      <details>
        <summary>
          {t.materials} · {t.actions}
        </summary>
        <div className="model-panel compare-fields">
          <Materials materials={m.materials ?? {}} change={(materials) => update({ materials })} errorPath="" />
          <FireActions
            actions={m.actions ?? {}}
            update={(actions) => update({ actions })}
            slab={draft.template === 'slab'}
            errorPath=""
          />
        </div>
      </details>
      {error && <p role="alert">{error}</p>}
      <div className="compare-tools">
        <button className="lab-button" onClick={cancel}>
          {es ? 'Cancelar' : 'Cancel'}
        </button>
        <button className="lab-button lab-primary" disabled={!!error} onClick={apply}>
          {es ? 'Aplicar cambios' : 'Apply changes'}
        </button>
      </div>
    </section>
  )
}
