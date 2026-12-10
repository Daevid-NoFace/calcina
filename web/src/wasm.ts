import { useEffect, useState } from 'react'
import init, { inspect } from './wasm/calcina_wasm.js'

// The module is initialised once for the main thread (the solver worker loads its own copy).
const ready = init().then(() => inspect)

/** `inspect` from the wasm module (null until loaded) and the load error, if any. */
export function useInspect() {
  const [state, setState] = useState<{ fn: typeof inspect | null; failed: boolean }>({ fn: null, failed: false })
  useEffect(() => {
    let live = true
    ready.then(
      (fn) => live && setState({ fn, failed: false }),
      () => live && setState({ fn: null, failed: true }),
    )
    return () => { live = false }
  }, [])
  return state
}
