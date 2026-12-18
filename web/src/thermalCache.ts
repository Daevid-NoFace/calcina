import { simulate, type Simulation } from './wasm/calcina_wasm.js'

/** One WASM allocation per worker. The returned handle is borrowed until the next request. */
export function thermalCache(run = simulate) {
  let current: Simulation | undefined
  return (input: string) => {
    if (current?.matchesThermalInputs(input)) return current
    // Release the old history before allocating the next one, even if run throws.
    current?.free()
    current = undefined
    current = run(input)
    return current
  }
}
