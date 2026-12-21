import { useLang, useT } from './i18n'
import type { TrackedPin } from './pins'
import type { Bar } from './reinforcement'

const es = {
  addBars: 'Añadir armadura', editBars: 'Revisar armadura',
  others: 'Otras isotermas', tracking: 'Seguimiento', dimensions: 'Cotas', bars: 'Temperatura de barras',
  maximum: 'Máxima', minimum: 'Mínima', depth: 'Profundidad a 500 °C', before: 'Sin alcanzar',
  history: 'Historial térmico', coordinates: 'Añadir por coordenadas', add: 'Añadir punto por coordenadas',
  point: 'Punto', of: 'de', rule: 'El séptimo punto sustituye al más antiguo.',
  replace: 'El siguiente punto sustituirá a', remove: 'Quitar', pending: 'Pendiente',
  waiting: 'Calculando el campo térmico…', at: 'Sección a', tee: 'Sección en T', unreinforced: 'Sin armadura',
  outside: 'Punto fuera de la T. Revisa X e Y.', missing: 'Completa las coordenadas.',
  choose: 'Selecciona una barra o un punto en la sección.', zones: 'Método de zonas',
}
const en: typeof es = {
  addBars: 'Add reinforcement', editBars: 'Review reinforcement',
  others: 'Other isotherms', tracking: 'Tracked locations', dimensions: 'Dimensions', bars: 'Bar temperatures',
  maximum: 'Maximum', minimum: 'Minimum', depth: '500 °C depth', before: 'Not reached',
  history: 'Temperature history', coordinates: 'Track by coordinates', add: 'Add point by coordinates',
  point: 'Point', of: 'of', rule: 'The seventh location replaces the oldest.',
  replace: 'The next location replaces', remove: 'Remove', pending: 'Pending',
  waiting: 'Calculating temperature field…', at: 'Section at', tee: 'T-section', unreinforced: 'No reinforcement',
  outside: 'Outside the T-section. Check X and Y.', missing: 'Enter the coordinates.',
  choose: 'Select a bar or point in the section.', zones: 'Zone method',
}

export function useThermalText() {
  const { lang } = useLang()
  const t = useT()
  const text = lang === 'es' ? es : en
  function barName(b: Bar, style: 'full' | 'short' | 'symbol' = 'short') {
    const face = t.editor[b.face]
    const n = (b.layer ? (b.layer + 1) + '.' : '') + (b.index + 1)
    if (style === 'symbol') return face[0] + n
    if (style === 'short') return face + ' ' + n
    return (lang === 'es' ? 'Barra ' + face.toLowerCase() : face + ' bar') + ' ' + n
  }
  function pinName(p: TrackedPin, symbol = false) {
    if (p.bar) return barName(p.bar, symbol ? 'symbol' : 'short')
    return (symbol ? 'P' : (p.pending ? t.editor.bar : text.point) + ' ') + p.num
  }
  const decimal = (n: number) => lang === 'es' ? n.toFixed(1).replace('.', ',') : n.toFixed(1)
  const temp = (v?: number | null) => v == null ? '—' : decimal(v) + ' °C'
  const mm = (v: number) => decimal(v).replace(/[,.]0$/, '')
  return { ...text, barName, pinName, decimal, temp, mm }
}
