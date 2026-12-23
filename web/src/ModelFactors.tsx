import { useEffect, useState } from 'react'
import { modelInput, type Compare } from './comparison'
import { useLang, useT } from './i18n'

type Step = { quantity: string; value: number; inputs: { quantity: string; value: number }[] }

export function ModelFactors({ json, minute, compare }: { json: string; minute: number; compare: Compare }) {
  const es = useLang().lang === 'es'
  const t = useT()
  const [bar, setBar] = useState(0)
  const [result, setResult] = useState<{ key: string; steps?: Step[][] }>()
  const key = json + minute
  useEffect(() => {
    let live = true
    const timer = setTimeout(() => {
      Promise.all(
        (['bisby', 'saafi'] as const).map(async (model) => {
          const trace = JSON.parse(await compare(modelInput(json, model), minute))
          return trace.aci[0].steps as Step[]
        }),
      )
        .then((steps) => {
          if (live) setResult({ key, steps })
        })
        .catch(() => {
          if (live) setResult({ key })
        })
    }, 90)
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [json, minute, compare, key])
  if (result?.key !== key) return <p>{t.computing}</p>
  if (!result.steps) return <p role="alert">{t.results.error}</p>
  const id = (s: Step) => s.inputs.find((i) => i.quantity === 'bar')?.value
  const indices = result.steps[0]
    .filter((s) => s.quantity === 'gfrp_strength_factor')
    .map(id)
    .filter((i): i is number => i != null)
  if (!indices.length) return <p>{es ? 'Sin factores para este minuto' : 'No factors at this minute'}</p>
  const selected = indices.includes(bar) ? bar : indices[0]
  const value = (steps: Step[], quantity: string, digits = 3) =>
    steps.find((s) => id(s) === selected && s.quantity === quantity)?.value.toFixed(digits) ?? '—'
  return (
    <div className="compare-tools compare-factors">
      <select
        className="lab-field"
        aria-label={t.editor.bar}
        value={selected}
        onChange={(e) => setBar(Number(e.target.value))}
      >
        {indices.map((i) => (
          <option key={i} value={i}>
            {t.editor.bar} {i + 1}
          </option>
        ))}
      </select>
      <strong>{value(result.steps[0], 'bar_temperature', 1)} °C</strong>
      {result.steps.map((steps, i) => (
        <span key={i}>
          {i ? 'Saafi' : 'Bisby'} · kf {value(steps, 'gfrp_strength_factor')} · kE {value(steps, 'gfrp_modulus_factor')}
        </span>
      ))}
    </div>
  )
}
