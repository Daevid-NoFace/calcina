import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { beforeAll, expect, it } from 'vitest'
import { DocumentLanguage } from './i18n'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { Plot, ResistancePanel } from './ResistancePanel'
import type { Check } from './resistance'
import { resistanceCurves } from './resistanceCurves'
import { en } from './i18n/en'

let beam: Check
let unloaded: Check
let negative: Check

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
  const file = JSON.parse(readFileSync(new URL('../../docs/examples/reinforced-120.json', import.meta.url), 'utf8'))
  const sim = simulate(JSON.stringify(file))
  try {
    beam = JSON.parse(sim.check(JSON.stringify(file)))
    unloaded = JSON.parse(sim.check(JSON.stringify({ ...file, actions: undefined })))
    negative = JSON.parse(sim.check(JSON.stringify({ ...file, actions: { m_ed_fi_knm: -30 } })))
  } finally {
    sim.free()
  }
})

function render(check: Check, minute: number, slab = false) {
  return renderToStaticMarkup(<DocumentLanguage lang="en">
    <ResistancePanel view="curves" check={check} minute={minute} seek={() => {}} slab={slab} />
  </DocumentLanguage>)
}

it('keeps the first failure fixed as the selected margin becomes a deficit', () => {
  const before = render(beam, 90)
  const after = render(beam, 105)
  expect(before).toContain('100.28')
  expect(before).toContain('83.6 %')
  expect(before).toContain('Margin</dt><dd class="res-pass">6.88 kN')
  expect(after).toContain('100.28')
  expect(after).toContain('109.2 %')
  expect(after).toContain('Deficit</dt><dd class="res-danger">2.95 kN')
  expect(after).toContain('89.8 %')
  expect(after).toContain('R90')
  expect(after).toContain('66.34 kN·m')
})

it('preserves sign and reference strip units independently of the visible direction', () => {
  expect(render(negative, 90)).toContain('Negative bending')
  expect(render(negative, 90)).toContain('-30.00 kN·m')
  const strip = render(beam, 105, true)
  expect(strip).toContain('32.05 kN/m')
  expect(strip).toContain('66.81 kN·m/m')
  const curves = resistanceCurves(negative, 'sagging', en.results)
  expect(curves.flex.at(-1)?.values[90]).toBe(-30)
})

it('omits checks without applied actions and leaves unknown shear intervals open', () => {
  const noDemand = render(unloaded, 105)
  expect(noDemand).toContain('No applied demand')
  expect(noDemand).not.toContain('E / R')
  expect(noDemand).not.toContain('First failure')
  expect(noDemand).not.toContain('data-series="action"')
  const partial = structuredClone(beam)
  partial.shear.failure = { status: 'indeterminate', first_unknown_min: 95 }
  partial.shear.points[105].resistance_n = null
  const gap = render(partial, 105)
  expect(gap).toContain('Indeterminate')
  expect(gap).not.toContain('109.2 %')
  expect(gap).toContain('66.81 kN·m')
  expect(gap).toMatch(/d="M[^"]+ M[^"]+" fill="none" stroke="#0075eb"/)
})

it('retains the document plot API, complete legend and height without interactive controls', () => {
  const { flex } = resistanceCurves(beam, 'auto', en.results)
  const plot = renderToStaticMarkup(<DocumentLanguage lang="en">
    <Plot title="Bending" unit="kN·m" curves={flex} minute={105} seek={() => {}} />
  </DocumentLanguage>)
  expect(plot).toContain('height:196px')
  expect(plot).toContain('class="cursor-crosshair"')
  expect(plot).toContain('viewBox="0 0 540 196"')
  expect(plot).toContain('66.81')
  expect(plot).toContain('66.34')
  expect(plot).not.toContain('<button')
})
