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
    .replace('table_', table + ' ')
    .replace('figure_', 'Fig. ')
    .replace(/^b_1([12])$/, '(B.1$1)')
    .replace(/^([bd])_/, (_, letter: string) => letter.toUpperCase() + '.')
    .replaceAll('_', '.')
  return code + ':2004 · ' + label
}
