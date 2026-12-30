import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { en } from './i18n/en'
import { es } from './i18n/es'
import type { Trace } from './reportData'

it('covers every solver quantity with Spanish and English text', () => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
  const json = readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8')
  const sim = simulate(json)
  try {
    const trace: Trace = JSON.parse(sim.trace(json, 45))
    const quantities = new Set(
      [...trace.isotherm500, ...trace.zones!, ...trace.shear.directions].flatMap((f) =>
        f.steps.map((s) => s.quantity),
      ),
    )
    // Rare branches that the reinforced beam does not exercise.
    quantities.add('zone_setback_defined')
    quantities.add('slab_adiabatic_laterals')
    for (const key of quantities) {
      expect(es.trace[key]?.trim(), key).toBeTruthy()
      expect(en.trace[key]?.trim(), key).toBeTruthy()
    }
    expect([...quantities].sort()).toEqual(Object.keys(es.trace).sort())
  } finally {
    sim.free()
  }
})
