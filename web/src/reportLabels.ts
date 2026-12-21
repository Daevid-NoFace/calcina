import { useLang } from './i18n'
import type { Report } from './report'

export const annexes = ['A', 'B', 'C', 'D', 'E', 'F'] as const
const methods = ['isotherm500', 'zones', 'shear'] as const

export function toggleAnnex(report: Report, key: Report['annexes'][number]) {
  const remove = report.annexes.includes(key)
  return {
    ...report,
    annexes: remove ? report.annexes.filter(a => a !== key) : [...report.annexes, key].sort((a, b) => a.localeCompare(b)),
    methods: !remove && key === 'F' && !report.methods.length ? [...methods] : report.methods,
  }
}

export function toggleMethod(report: Report, method: Report['methods'][number]) {
  const next = report.methods.includes(method)
    ? report.methods.filter(m => m !== method)
    : [...report.methods, method]
  return { ...report, methods: next, annexes: next.length ? report.annexes : report.annexes.filter(a => a !== 'F') }
}

const es = {
  index: 'Índice de la memoria',
  configure: 'Configurar memoria',
  identity: 'Identificación y notas',
  previous: 'Página anterior',
  next: 'Página siguiente',
  annexes: 'Anejos',
  methods: 'Métodos del anejo F',
  zones: 'Método de zonas',
  back: 'Volver a Resistencia',
  worked: 'Ver desarrollo matemático',
  rating: 'Clase de flexión · 500 °C',
  bending: 'Fallo a flexión · 500 °C',
  depth: 'Profundidad de 500 °C',
  print: 'Imprimir memoria térmica',
  noBars: 'Sin armadura',
  correct: 'Corregir en Modelado',
  add: 'Añadir armadura',
  thermal: 'Puedes consultar e imprimir la memoria térmica.',
  unavailable: 'Los anejos C–F requieren una armadura válida.',
  notChecked: 'No se ha comprobado la resistencia mecánica.',
  pages: (count: number) => count + (count === 1 ? ' página' : ' páginas'),
  overload: (method: string, value: string) => method + ' supera la resistencia en ' + value + '.',
  scope: (rating: string) => rating + ' solo se aplica a la flexión por isoterma (tabla B.1).',
}

const en: typeof es = {
  index: 'Report contents',
  configure: 'Configure report',
  identity: 'Identification and notes',
  previous: 'Previous page',
  next: 'Next page',
  annexes: 'Annexes',
  methods: 'Annex F methods',
  zones: 'Zone method',
  back: 'Back to Resistance',
  worked: 'View worked calculations',
  rating: 'Bending class · 500 °C',
  bending: 'Bending failure · 500 °C',
  depth: '500 °C depth',
  print: 'Print thermal report',
  noBars: 'No reinforcement',
  correct: 'Correct in Modeling',
  add: 'Add reinforcement',
  thermal: 'You can review and print the thermal report.',
  unavailable: 'Annexes C–F require valid reinforcement.',
  notChecked: 'Mechanical resistance has not been checked.',
  pages: count => count + (count === 1 ? ' page' : ' pages'),
  overload: (method, value) => method + ' demand exceeds resistance by ' + value + '.',
  scope: rating => rating + ' applies only to isotherm bending (Table B.1).',
}

export function useReportLabels() {
  return useLang().lang === 'es' ? es : en
}

export const languageNames = { es: 'Español', en: 'English' }
export const workedMethods = methods
