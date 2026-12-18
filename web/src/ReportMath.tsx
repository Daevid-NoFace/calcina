import { memo } from 'react'
import katex from 'katex'
import 'katex/dist/katex.min.css'
import { useLang, useT } from './i18n'
import { numberFor, reference, tex } from './mathFormat'
import type { Step } from './reportData'

/** Only controlled formulas and numeric trace values enter KaTeX. */
export const Calculation = memo(function Calculation({
  why,
  source,
  formula,
  substitution,
  result,
}: {
  why: string
  source: Step
  formula: string
  substitution: string
  result: string
}) {
  const d = useT().report
  const { lang } = useLang()
  // Keep argument separators distinct from Spanish decimal commas in numeric expressions.
  const general = lang === 'es' ? formula.replace(/(\d)\.(\d)/g, '$1{,}$2') : formula
  const numeric = lang === 'es' ? substitution.replace(/(?<!\\),(?=[0-9(\\])/g, ';\\,') : substitution
  if ([general, numeric, result].some((line) => line.includes('?')))
    return <p className="notice">{d.partialMath}</p>
  return (
    <div className="derivation">
      <p>{why}</p>
      {[general, numeric, result].map((line, i) => (
        <div
          key={i}
          className="math-line"
          dangerouslySetInnerHTML={{
            __html: katex.renderToString(line, { displayMode: true, trust: false, strict: 'error' }),
          }}
        />
      ))}
      <small>{reference(source, d.tableRef)}</small>
    </div>
  )
})

export function Interpolation({ source, symbol }: { source: Step; symbol: string }) {
  const d = useT().report
  const n = numberFor(useLang().lang)
  if (!source.interpolation) return <p className="notice">{d.partialMath}</p>
  const {
    temperatures_c: [a, b],
    factors: [l, h],
    evaluated_c: t,
    value,
  } = source.interpolation
  return (
    <Calculation
      source={source}
      why={d.lookup}
      formula={a === b ? tex`${symbol}=k(T_1)` : tex`${symbol}=k_1+\frac{T-T_1}{T_2-T_1}(k_2-k_1)`}
      substitution={
        a === b
          ? tex`k(${n(t)}\,^\circ\mathrm C)`
          : tex`${n(l)}+\frac{${n(t)}-${n(a)}}{${n(b)}-${n(a)}}(${n(h)}-${n(l)})`
      }
      result={tex`${symbol}=${n(value, 6)}`}
    />
  )
}
