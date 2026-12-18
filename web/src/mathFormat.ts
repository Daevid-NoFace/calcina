import type { Lang } from './i18n'
import type { Step } from './reportData'

export const tex = String.raw

/** Numeric arguments only. Keep the decimal comma inside an ordinary TeX atom. */
export function numberFor(lang: Lang) {
  return (value: number | undefined, digits = 4) => {
    if (value == null || !Number.isFinite(value)) return '?'
    const v = Math.abs(value)
    const exp = v > 0 && v < 10 ** -Math.min(digits, 5) ? Math.floor(Math.log10(v)) : 0
    const mantissa = Number((v / 10 ** exp).toFixed(digits)).toString()
    const n = (lang === 'es' ? mantissa.replace('.', '{,}') : mantissa) + (exp ? tex`\times10^{${exp}}` : '')
    return value < 0 ? '(-' + n + ')' : n
  }
}

export function reference(s: Step, table: string) {
  const [standard, part] = s.clause.split('.')
  if (standard === 'calcina') return 'Calcina'
  const code = standard === 'ec2_1_1' ? 'EN 1992-1-1' : 'EN 1992-1-2'
  const label = part
    .replace('table_b_', table + ' B.')
    .replace('table_', table + ' ')
    .replace('figure_', 'Fig. ')
    .replace(/^b_1([12])$/, '(B.1$1)')
    .replace(/^([bd])_/, (_, letter: string) => letter.toUpperCase() + '.')
    .replaceAll('_', '.')
  return code + ':2004 · ' + label
}

/** Keep long numerical substitutions readable. Only the displayed subtotal
 * is grouped. The individual terms remain in the table and WASM supplies
 * the final result. Indices run from 1 through the number of steel terms. */
export function steelSum<T>(
  terms: T[],
  n: ReturnType<typeof numberFor>,
  value: (item: T) => number,
  expression: (item: T) => string,
) {
  const expanded = terms.map(expression)
  if (terms.length <= 5 && expanded.join('+').length < 135) return expanded.join('+')
  const subtotal = terms.reduce((sum, item) => sum + value(item), 0)
  return tex`\underbrace{${n(subtotal, 6)}}_{i=1\,\ldots\,${terms.length}}`
}
