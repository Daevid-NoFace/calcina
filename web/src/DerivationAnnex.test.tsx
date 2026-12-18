import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { beforeAll, expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { DocumentLanguage } from './i18n'
import { readReport, type ReportFile } from './report'
import { reportRows, type Trace } from './reportData'
import { numberFor } from './mathFormat'
import DerivationAnnex from './DerivationAnnex'

const beam = JSON.parse(readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8'))
beforeAll(() => initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) }))

function render(file: ReportFile, project = beam, change?: (trace: Trace) => void) {
  const json = JSON.stringify(project)
  const sim = simulate(json)
  try {
    const report = readReport(file, 60, 'es')
    const rows = reportRows(
      JSON.parse(sim.check(json)),
      report.minute,
      report.directions,
      !!project.section.slab,
    )
    const trace: Trace = JSON.parse(sim.trace(json, report.minute))
    change?.(trace)
    const html = renderToStaticMarkup(
      <DocumentLanguage lang={report.language}>
        <DerivationAnnex {...{ rows, trace, report }} fmt={(v, d = 2) => v?.toFixed(d) ?? '—'} />
      </DocumentLanguage>,
    )
    expect(html).not.toMatch(/katex-error|undefined|NaN|Infinity|Faltan datos|Insufficient data/)
    const math = Array.from(
      html.matchAll(/<annotation encoding="application\/x-tex">(.*?)<\/annotation>/g),
      (m) => m[1],
    )
    return { html, math, rows }
  } finally {
    sim.free()
  }
}

it('renders real trace values, three equations per step, and checks only the loaded face', () => {
  const { html, math, rows } = render({ minute: 45, directions: 'both' })
  expect(html).toContain('Barra representativa · 4')
  expect(html).toContain('EN 1992-1-2:2004 · Fig. 4.2a')
  expect(html).toContain('EN 1992-1-2:2004 · (B.11)')
  expect(math.length).toBe(3 * html.split('class="derivation"').slice(1).length)
  expect(math.filter((line) => line.startsWith('\\eta=') && line.endsWith('\\,\\%'))).toHaveLength(3)
  for (const row of rows) {
    const symbol = row.method === 'shear' ? 'V' : 'M'
    const result = numberFor('es')(row.capacity!, symbol === 'V' ? 3 : 2)
    expect(math.some((line) => line.includes(symbol + '_{Rd,fi}=' + result + '\\,'))).toBe(true)
  }
})

it('derives only zones at ambient temperature for both directions without demand', () => {
  const { html, math } = render(
    { minute: 0, language: 'en', methods: ['zones'] },
    { ...beam, actions: undefined },
  )
  expect(html).toContain('uniform initial 20 °C')
  expect(html.match(/<h3>/g)).toHaveLength(2)
  expect(math.filter((s) => s.includes('M_{Rd,fi}='))).toHaveLength(4)
  expect(math.join('')).not.toMatch(/V_\{Rd|\\eta=/)
})

it('handles a slab without stirrups and keeps per-metre units', () => {
  const { math, html } = render(
    { minute: 30, language: 'en', methods: ['shear'] },
    { ...beam, section: { slab: { h: 200 } }, reinforcement: { bottom: beam.reinforcement.bottom } },
  )
  expect(html).toContain('Without stirrups')
  expect(math.join('')).toContain('kN/m')
  expect(math.join('')).not.toContain('V_{Rd,s}')
})

it('retains the other direction when equilibrium is unavailable', () => {
  const { html, math } = render({ minute: 45, directions: 'both', methods: ['isotherm500'] }, beam, (t) => {
    t.isotherm500[0].resistance = { status: 'indeterminate' }
  })
  expect(html).toContain('No se pudo resolver el equilibrio')
  expect(math.filter((s) => s.includes('M_{Rd,fi}='))).toHaveLength(2)
})

it('groups long sums in the substitution and keeps all individual bar values', () => {
  const { math, html } = render(
    { minute: 15, methods: ['isotherm500', 'shear'] },
    {
      ...beam,
      section: { rect: { b: 700, h: 500 } },
      reinforcement: { bottom: [{ n: 12, diameter_mm: 16, a_mm: 40 }] },
    },
  )
  expect(math.some((line) => line.includes('\\underbrace'))).toBe(true)
  expect(html).toContain('<th>12</th>')
  expect(math.some((line) => line.includes('M_{Rd,fi}='))).toBe(true)
})
