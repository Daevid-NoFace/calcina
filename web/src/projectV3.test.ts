import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { initSync, inspect, simulate } from './wasm/calcina_wasm.js'
import { projectV4, rowPrefill, sharedProperties, type Gfrp } from './projectV3'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

it.each(['tee', 'reinforced', 'hybrid-astm'])('upgrades %s without changing thermal inputs', name => {
  const input = readFileSync(new URL(`../../docs/examples/${name}.json`, import.meta.url), 'utf8')
  const original = JSON.parse(input)
  const saved = projectV4(original)
  expect(original).toEqual(JSON.parse(input))
  expect(saved.version).toBe(4)
  if (original.version === 3) expect(saved).toEqual({ ...original, version: 4 })
  if (original.version === 2) {
    const steel = { material: { type: 'steel' } }
    expect(saved.reinforcement).toMatchObject({ bottom: [steel], top: [steel], stirrups: steel })
  }
  const json = JSON.stringify(saved)
  const mesh = inspect(json, false)
  const run = simulate(input)
  try {
    expect(mesh.ok).toBe(true)
    expect(run.matchesThermalInputs(json)).toBe(true)
    if (saved.reinforcement) expect(JSON.parse(run.check(json))).toEqual(JSON.parse(run.check(input)))
  } finally {
    mesh.free()
    run.free()
  }
})

const material: Gfrp = { type: 'gfrp', f_fu_mpa: 1000, e_f_mpa: 50000, t_g_c: 110 }
const row = { n: 3, diameter_mm: 16, a_mm: 40, material }

it('prefills only unambiguous rows and treats omitted model as Bisby', () => {
  const explicit = { ...material, model: 'bisby' as const }
  expect(rowPrefill({ bottom: [row], top: [{ ...row, material: explicit }] })).toEqual(explicit)
  for (const change of [{ t_g_c: undefined }, { model: 'saafi' as const }, { e_f_mpa: 48000 }, { f_fu_mpa: 900 }]) {
    expect(rowPrefill({ bottom: [row], top: [{ ...row, material: { ...material, ...change } }] })).toBeUndefined()
  }
})

it('requires explicit copying from stirrups and transfers only shared properties', () => {
  const stirrups = { diameter_mm: 8, spacing_mm: 150, legs: 2, cover_mm: 20, f_fb_mpa: 450, material }
  expect(rowPrefill({ stirrups })).toBeUndefined()
  expect(sharedProperties(material)).toEqual({ type: 'gfrp', f_fu_mpa: 1000, e_f_mpa: 50000, model: 'bisby' })
})
