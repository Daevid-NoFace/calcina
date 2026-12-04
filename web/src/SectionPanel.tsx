import { useState } from 'react'
import { useT } from './i18n'

export type FaceKey = 'bottom' | 'top' | 'left' | 'right'
export interface Form {
  b: string
  h: string
  dur: string
  faces: Record<FaceKey, boolean>
}

export const BEAM: Form = { b: '300', h: '500', dur: '120', faces: { bottom: true, top: false, left: true, right: true } }
export const SLAB: Form = { b: '1000', h: '200', dur: '120', faces: { bottom: true, top: false, left: false, right: false } }

const inRange = (s: string) => s.trim() !== '' && Number(s) >= 100 && Number(s) <= 2000
export const validDur = (s: string) => {
  const n = Number(s)
  return s.trim() !== '' && Number.isInteger(n) && n >= 15 && n <= 240 && n % 15 === 0
}
export const anyFace = (f: Form['faces']) => Object.values(f).some(Boolean)
export const isValid = (f: Form) => inRange(f.b) && inRange(f.h) && validDur(f.dur) && anyFace(f.faces)

const same = (f: Form, p: Form) =>
  Number(f.b) === Number(p.b) && Number(f.h) === Number(p.h) && (Object.keys(p.faces) as FaceKey[]).every((k) => f.faces[k] === p.faces[k])

const field = 'h-11 box-border rounded-lg px-3 font-[inherit] tabular-nums'

function NumberField({ id, label, unit, value, onChange, error, attrs }: {
  id: string; label: string; unit: string; value: string; onChange: (v: string) => void; error?: string
  attrs?: React.InputHTMLAttributes<HTMLInputElement>
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="font-medium text-slate-700">
        {label} <span className="font-normal text-slate-600">[{unit}]</span>
      </label>
      <input
        id={id}
        type="number"
        inputMode="numeric"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        aria-invalid={!!error}
        aria-describedby={error ? `err-${id}` : undefined}
        className={`${field} ${error ? 'border-2 border-danger' : 'border border-slate-300'}`}
        {...attrs}
      />
    </div>
  )
}

export function SectionPanel({ form, setForm }: { form: Form; setForm: (f: Form) => void }) {
  const t = useT()
  const [more, setMore] = useState(false)
  const chip = (on: boolean) =>
    `min-h-11 cursor-pointer rounded-full border px-4 text-[13px] font-semibold ${on ? 'border-slate-900 bg-slate-900 text-white' : 'border-slate-300 bg-white text-slate-700'}`
  const errB = inRange(form.b) ? undefined : t.errB
  const errH = inRange(form.h) ? undefined : t.errH
  const errD = validDur(form.dur) ? undefined : t.errDur
  const errF = anyFace(form.faces) ? undefined : t.errFaces

  const face = (key: FaceKey, box: string, bar: string, align: string) => {
    const on = form.faces[key]
    return (
      <button
        type="button"
        aria-pressed={on}
        aria-label={`${t.faces[key]}: ${on ? t.on : t.off}`}
        onClick={() => setForm({ ...form, faces: { ...form.faces, [key]: !on } })}
        className={`flex cursor-pointer border-0 bg-transparent p-0 ${box} ${align}`}
      >
        <span className={`block rounded ${bar} ${on ? 'bg-fire' : 'bg-unexposed'}`} />
      </button>
    )
  }

  return (
    <section aria-labelledby="sec-title" className="box-border flex max-w-[380px] flex-[1_1_320px] flex-col gap-5 rounded-xl border border-slate-200 bg-white p-6">
      <h2 id="sec-title" className="m-0 text-[15px] font-semibold">{t.section}</h2>
      <div className="flex flex-wrap gap-2">
        <button type="button" aria-pressed={same(form, BEAM)} className={chip(same(form, BEAM))} onClick={() => setForm({ ...BEAM, dur: form.dur })}>{t.beamPreset}</button>
        <button type="button" aria-pressed={same(form, SLAB)} className={chip(same(form, SLAB))} onClick={() => setForm({ ...SLAB, dur: form.dur })}>{t.slabPreset}</button>
      </div>
      <div className="grid grid-cols-2 gap-3">
        <NumberField id="in-b" label={t.width} unit="mm" value={form.b} onChange={(b) => setForm({ ...form, b })} error={errB} />
        <NumberField id="in-h" label={t.height} unit="mm" value={form.h} onChange={(h) => setForm({ ...form, h })} error={errH} />
      </div>
      {errB && <p id="err-in-b" role="alert" className="-mt-2 m-0 text-[13px] text-danger">{errB}</p>}
      {errH && <p id="err-in-h" role="alert" className="-mt-2 m-0 text-[13px] text-danger">{errH}</p>}

      <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
        <legend className="mb-2 p-0 font-medium text-slate-700">{t.exposed}</legend>
        <div className="grid grid-cols-[44px_120px_44px] grid-rows-[44px_120px_44px] items-center justify-center justify-items-center">
          <span />
          {face('top', 'h-11 w-[120px] items-end', 'h-2 w-[120px]', '')}
          <span />
          {face('left', 'h-[120px] w-11 justify-end', 'h-[120px] w-2', '')}
          <div aria-hidden="true" className="flex h-[120px] w-[120px] items-center justify-center bg-slate-200 text-xs text-slate-600">
            {Number(form.b) || '—'} × {Number(form.h) || '—'}
          </div>
          {face('right', 'h-[120px] w-11 justify-start', 'h-[120px] w-2', '')}
          <span />
          {face('bottom', 'h-11 w-[120px] items-start', 'h-2 w-[120px]', '')}
          <span />
        </div>
        <p className="m-0 flex items-center justify-center gap-3 text-xs text-slate-600">
          <span className="inline-flex items-center gap-1.5"><span className="h-1.5 w-4 rounded-[3px] bg-fire" />{t.exposedKey}</span>
          <span className="inline-flex items-center gap-1.5"><span className="h-1.5 w-4 rounded-[3px] bg-unexposed" />{t.unexposedKey}</span>
        </p>
        <p className="m-0 text-center text-xs text-slate-600">{t.clickHint}</p>
        {errF && <p id="err-faces" role="alert" className="m-0 text-center text-[13px] text-danger">{errF}</p>}
      </fieldset>

      <NumberField id="in-d" label={t.duration} unit="min" value={form.dur} onChange={(dur) => setForm({ ...form, dur })} error={errD} attrs={{ step: 15, min: 15, max: 240 }} />
      {errD && <p id="err-in-d" role="alert" className="-mt-2 m-0 text-[13px] text-danger">{errD}</p>}

      <div className="flex flex-col gap-1 border-t border-slate-200 pt-4">
        <span className="text-xs font-semibold text-slate-700">{t.hypTitle}</span>
        <span className="text-xs leading-relaxed text-slate-600">{t.hyp}</span>
      </div>

      <div role="note" className="flex gap-2 rounded-lg border border-amber-300 bg-amber-50 p-3 text-xs leading-relaxed text-amber-900">
        <span aria-hidden="true" className="text-base leading-none">⚠</span>
        <div className="flex flex-col gap-1">
          <strong>{t.spallingTitle}</strong>
          <span id="spalling-text">{more ? t.spallingLong : t.spallingShort}</span>
          <button
            type="button"
            aria-expanded={more}
            aria-controls="spalling-text"
            onClick={() => setMore(!more)}
            className="min-h-8 w-fit cursor-pointer border-0 bg-transparent p-0 text-left text-xs font-semibold text-amber-900 underline focus-visible:outline-2 focus-visible:outline-accent"
          >{more ? t.spallingLess : t.spallingMore}</button>
        </div>
      </div>
    </section>
  )
}
