import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { beforeAll, expect, it } from 'vitest'
import { DocumentLanguage } from './i18n'
import { FireSummary, FireTrace } from './FireReport'
import { governingBar, type Format, type Trace } from './reportData'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import type { ThermalMetadata } from './types'
import type { Check } from './resistance'
import type { AciTrace } from './AciReport'
import type { AciCheck } from './AciPanel'

beforeAll(() => initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) }))
const load = (name: string) =>
  JSON.parse(readFileSync(new URL('../../docs/examples/' + name + '.json', import.meta.url), 'utf8'))
const beam = load('parametric-beam')
const fmt: Format = (v, d = 2) => (v == null ? '—' : v.toFixed(d))

it.each(['parametric-beam', 'parametric-sx042a'])('prints every Annex A trace value from %s', (name) => {
  const project = load(name)
  const sim = simulate(JSON.stringify(project))
  try {
    const metadata: ThermalMetadata = JSON.parse(sim.thermal_metadata())
    const a = metadata.annex_a!
    const output = renderToStaticMarkup(
      <DocumentLanguage lang="en">
        <FireTrace metadata={metadata} fmt={fmt} />
      </DocumentLanguage>,
    )
    for (const n of [a.gamma, a.gamma_lim, a.gamma_heating, a.k, a.cooling_end_min, a.peak_min, a.t_star_max_h])
      expect(output).toContain(fmt(n, 6))
    for (const n of [a.t_vent_min, a.t_lim_min, a.cooling_rate_c_per_min, project.fire.parametric.o])
      expect(output).toContain(fmt(n, 4))
    expect(output).toContain(fmt(a.peak_c) + ' °C')
    expect(output).toContain(a.heating_equations)
    expect(output).toContain(a.cooling_equations)
    expect(output).toContain(a.gamma_lim == null ? 'Ventilation controlled' : 'Fuel controlled')
  } finally {
    sim.free()
  }
})

it.each([
  [240, 7.6, 'enfriamiento'],
  [240, 8.5, 'calentamiento'],
  [240, 1, 'Resiste el ciclo completo'],
  [15, 1, 'Incendio no completado'],
] as const)('reports the full cycle for %i min and %f kN·m', (duration_min, m_ed_fi_knm, expected) => {
  const input = JSON.stringify({ ...beam, duration_min, actions: { m_ed_fi_knm } })
  const sim = simulate(input)
  try {
    const metadata = JSON.parse(sim.thermal_metadata())
    const check: Check = JSON.parse(sim.check(input))
    const output = renderToStaticMarkup(
      <DocumentLanguage lang="es">
        <FireSummary metadata={metadata} check={check} minute={Math.min(duration_min, 32)} fmt={fmt} slab={false} />
      </DocumentLanguage>,
    )
    expect(output).toContain(expected)
    expect(output).not.toMatch(/R\d+|NaN|undefined/)
    if (m_ed_fi_knm === 7.6) {
      expect(output).toContain('22.65 min')
      expect(output).toContain('27 min')
      expect(output).toContain('7.437 kN·m')
      expect(output).toContain('recuperación')
    }
  } finally {
    sim.free()
  }
})

it('keeps current and governing cold-worked bar temperatures separate', () => {
  const input = JSON.stringify({ ...beam, materials: { steel: 'cold_worked' } })
  const sim = simulate(input)
  try {
    const check: Check = JSON.parse(sim.check(input))
    const trace: Trace = JSON.parse(sim.trace(input, 120))
    expect(governingBar(trace.isotherm500, 0)).toBeGreaterThan(check.bar_temperatures_c[120][0])
    expect(governingBar(undefined, 0)).toBeUndefined()
  } finally {
    sim.free()
  }
})

it('uses the material-specific bar trace for hybrid reinforcement', () => {
  const input = JSON.stringify({ ...load('hybrid-astm'), duration_min: 120, version: 4, fire: beam.fire })
  const sim = simulate(input)
  try {
    const check: AciCheck = JSON.parse(sim.check(input))
    const trace: AciTrace = JSON.parse(sim.trace(input, 120))
    expect(governingBar(trace.aci, 0)).toBeGreaterThan(check.bar_temperatures_c[120][0])
    expect(governingBar(trace.aci, 3)).toBeCloseTo(check.bar_temperatures_c[120][3], 8)
  } finally {
    sim.free()
  }
})
