import init, { simulate } from './wasm/calcina_wasm.js'
import { rectProject } from './project'
import type { SolverRequest, SolverResponse } from './types'

// The wasm module is initialised once, on the first request.
const ready = init()

self.addEventListener('message', async (e: MessageEvent<SolverRequest>) => {
  const { id, input } = e.data
  let res: SolverResponse
  let transfer: Transferable[] = []
  try {
    await ready
    const sim = simulate(rectProject(input))
    try {
      // Each getter copies; call it once.
      const { nodes, triangles, outline, frames, d500 } = sim
      res = { id, ok: true, nodes, triangles, outline, minutes: sim.minutes, frames, d500 }
      transfer = [nodes.buffer, triangles.buffer, outline.buffer, frames.buffer, d500.buffer]
    } finally {
      sim.free()
    }
  } catch (err) {
    res = { id, ok: false, error: err instanceof Error ? err.message : String(err) }
  }
  self.postMessage(res, { transfer })
})
