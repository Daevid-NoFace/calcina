import init from './wasm/calcina_wasm.js'
import { thermalCache } from './thermalCache'
import type { MechanicalRequest, MechanicalResponse, SolverRequest, SolverResponse } from './types'

// The wasm module is initialised once, on the first request.
const ready = init()
const simulationFor = thermalCache()

self.addEventListener('message', async (e: MessageEvent<SolverRequest | MechanicalRequest>) => { // NOSONAR: dedicated worker, messages only come from its owning page
  const { id, input } = e.data
  let res: SolverResponse
  let transfer: Transferable[] = []
  try {
    await ready
    const sim = simulationFor(input)
    if (e.data.kind === 'compare') {
      const json = sim.compare(input, e.data.request)
      self.postMessage({ id, ok: true, kind: 'compare', json } satisfies MechanicalResponse)
      return
    }
    if (e.data.kind === 'check' || e.data.kind === 'trace') {
      let json: string
      let fieldError: string | undefined
      if (e.data.kind === 'trace') json = sim.trace(input, e.data.minute)
      else {
        try {
          json = sim.check(input, e.data.fields)
        } catch (error) {
          if (!e.data.fields) throw error
          // Invalid anchorage data must not hide a valid span check.
          json = sim.check(input)
          fieldError = error instanceof Error ? error.message : String(error)
        }
      }
      self.postMessage({ id, ok: true, kind: e.data.kind, json, fieldError } satisfies MechanicalResponse)
      return
    }
    // Transfer only display copies. The f64 history stays in WASM.
    const { nodes, triangles, outline, exposure, frames, d500 } = sim
    res = { id, ok: true, metadata: JSON.parse(sim.thermal_metadata()), nodes, triangles, outline, exposure, minutes: sim.minutes, frames, d500 }
    transfer = [nodes.buffer, triangles.buffer, outline.buffer, exposure.buffer, frames.buffer, d500.buffer]
  } catch (err) {
    res = { id, ok: false, error: err instanceof Error ? err.message : String(err) }
  }
  self.postMessage(res, { transfer })
})
