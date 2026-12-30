import { readFileSync } from 'node:fs'
import { beforeAll, expect, it } from 'vitest'
import { initSync, simulate } from './wasm/calcina_wasm.js'
import { equilibrium, step, truss } from './mechanicsData'
import { input, type Trace } from './reportData'

const beam = JSON.parse(readFileSync(new URL('../../docs/examples/reinforced.json', import.meta.url), 'utf8'))
beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

function sample(theta?: number): Trace {
  const reinforcement = {
    ...beam.reinforcement,
    stirrups: theta ? { ...beam.reinforcement.stirrups, theta_deg: theta } : undefined,
  }
  const json = JSON.stringify({ ...beam, reinforcement, actions: undefined })
  const sim = simulate(json)
  try {
    return JSON.parse(sim.trace(json, 45))
  } finally {
    sim.free()
  }
}

it('reconstructs the force balance and signed bending moment for both methods and faces', () => {
  const trace = sample(45)
  for (const f of [...trace.isotherm500, ...trace.zones!]) {
    const data = equilibrium(f, 5)!
    const sign = f.bending === 'sagging' ? 1 : -1
    expect(sign * (data.face - data.axis)).toBeCloseTo(step(f.steps, 'neutral_axis_depth')!.value, 12)
    expect(data.levels).toHaveLength(2)
    const sum = data.levels.reduce((v, b) => v + b.force, data.concrete.force)
    expect(sum).toBeCloseTo(step(f.steps, 'force_residual')!.value, 6)
    const moment = [data.concrete, ...data.steel].reduce((v, b) => v - sign * b.arm * b.force, 0)
    // The tiny residual makes the choice of moment reference matter below 0.001 N·m.
    expect(moment).toBeCloseTo(step(f.steps, 'bending_resistance')!.value, 2)
    expect(equilibrium({ ...f, steps: f.steps.filter((s) => s.quantity !== 'bar_stress') }, 5)).toBeNull()
    expect(equilibrium({ ...f, resistance: { status: 'indeterminate' } }, 5)).toBeNull()
  }
})

it.each([30, 45])('preserves the angle of %i degrees and the calculated lever arm', (theta) => {
  const trace = sample(theta)
  expect(trace.shear.directions).toHaveLength(2)
  for (const { steps } of trace.shear.directions) {
    const geometry = truss(steps)!
    expect((Math.atan2(geometry.rise, geometry.pitch) * 180) / Math.PI).toBeCloseTo(theta, 10)
    expect(geometry.z).toBe(input(step(steps, 'v_rd_s'), 'z_m'))
  }
})

it('omits the truss when only concrete contributes', () => {
  for (const direction of sample().shear.directions) {
    expect(direction.outcome).toBe('concrete')
    expect(truss(direction.steps)).toBeNull()
    expect(direction.resistance_n).toBe(step(direction.steps, 'v_rd_c')!.value)
  }
})
