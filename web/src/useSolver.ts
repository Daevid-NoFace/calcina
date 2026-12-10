import { useEffect, useRef, useState } from 'react'
import type { SolverRequest, SolverResponse, SolverResult } from './types'

const DEBOUNCE_MS = 300

/**
 * Runs the solver in a worker. Input changes are debounced; only one request
 * is ever in flight, and the latest input waits as `pending` (coalescing).
 * The last valid result is kept while computing or when `input` is null.
 */
export function useSolver(input: string | null) {
  const [result, setResult] = useState<SolverResult | null>(null)
  const [computing, setComputing] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const enqueue = useRef<(i: string) => void>(() => {})
  const hasResult = useRef(false)

  useEffect(() => {
    let worker: Worker
    let nextId = 0
    let inFlight: { id: number; input: string } | null = null
    let pending: string | null = null

    const pump = () => {
      if (inFlight || !pending) return
      inFlight = { id: ++nextId, input: pending }
      pending = null
      setComputing(true)
      worker.postMessage({ id: inFlight.id, input: inFlight.input } satisfies SolverRequest)
    }
    const spawn = () => {
      worker = new Worker(new URL('./solver.worker.ts', import.meta.url), { type: 'module' })
      worker.onmessage = onMessage
      worker.onerror = onError
    }
    const onMessage = (e: MessageEvent<SolverResponse>) => {
      const r = e.data
      if (!inFlight || r.id !== inFlight.id) return
      const sent = inFlight.input
      inFlight = null
      hasResult.current = true // any reply (ok or error) ends the first-run fast path
      if (!pending) {
        setComputing(false)
        if (r.ok) {
          const { id: _id, ok: _ok, ...rest } = r
          setResult({ ...rest, input: sent })
          setError(null)
        } else setError(r.error)
      }
      pump() // stale replies (newer input pending) are dropped
    }
    const onError = (e: ErrorEvent) => {
      worker.terminate()
      inFlight = null
      hasResult.current = true
      setComputing(false)
      setError(e.message || 'worker crashed')
      spawn()
      pump() // send any input that arrived meanwhile
    }
    spawn()
    enqueue.current = (i) => {
      pending = i
      pump()
    }
    return () => worker.terminate()
  }, [])

  useEffect(() => {
    if (!input) return
    // First computation runs immediately; later ones are debounced.
    const t = setTimeout(() => enqueue.current(input), hasResult.current ? DEBOUNCE_MS : 0)
    return () => clearTimeout(t)
  }, [input])

  return { result, computing, error }
}
