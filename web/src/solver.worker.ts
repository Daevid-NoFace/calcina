import init, { simulate } from './wasm/pyrosec_wasm.js'
import type { SolverRequest, SolverResponse } from './types'

// The wasm module is initialised once, on the first request.
const ready = init()

self.addEventListener('message', async (e: MessageEvent<SolverRequest>) => {
  const { id, input } = e.data
  let res: SolverResponse
  let transfer: Transferable[] = []
  try {
    await ready
    const { b, h, faces, duration } = input
    const sim = simulate(b, h, faces.bottom, faces.top, faces.left, faces.right, duration)
    // Each getter copies; call it once.
    const frames = sim.frames
    const d500 = sim.d500
    res = { id, ok: true, nx: sim.nx, ny: sim.ny, minutes: sim.minutes, frames, d500 }
    transfer = [frames.buffer, d500.buffer]
    sim.free()
  } catch (err) {
    res = { id, ok: false, error: err instanceof Error ? err.message : String(err) }
  }
  self.postMessage(res, { transfer })
})
