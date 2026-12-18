import type { Trace } from './reportData'
import { useEffect, useRef, useState } from 'react'
import type { Check } from './resistance'
import type { MechanicalRequest, MechanicalResponse, SolverRequest, SolverResponse, SolverResult } from './types'

const DEBOUNCE_MS = 300

/**
 * Runs the solver in a worker. Input changes are debounced; only one thermal request
 * is ever in flight, and the latest input waits as `pending` (coalescing).
 * The last valid result is kept while computing or when `input` is null.
 */
export function useSolver(input: string | null, requested: string | null, minute: number | null = null) {
  type TraceKey = { json: string; minute: number }
  const [detail, setDetail] = useState<(TraceKey & { data: Trace | null }) | null>(null)
  const requestTrace = useRef<(key: TraceKey) => void>(() => {})
  const requestCheck = useRef<(json: string) => void>(() => {})
  const [checked, setChecked] = useState<{ json: string; data: Check | null } | null>(null)
  const [result, setResult] = useState<SolverResult | null>(null)
  const [computing, setComputing] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const enqueue = useRef<(i: string) => void>(() => {})
  const hasResult = useRef(false)

  useEffect(() => {
    let worker: Worker
    let nextId = 0
    let tracing: (TraceKey & { id: number }) | null = null
    requestTrace.current = key => {
      tracing = { ...key, id: ++nextId }
      worker.postMessage({ id: tracing.id, input: key.json, minute: key.minute, kind: 'trace' } satisfies MechanicalRequest)
    }
    let checking: { id: number; json: string } | null = null
    requestCheck.current = json => {
      if (checking?.json === json) return
      checking = { id: ++nextId, json }
      worker.postMessage({ id: checking.id, input: json, kind: 'check' } satisfies MechanicalRequest)
    }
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
    const onMessage = (e: MessageEvent<SolverResponse | MechanicalResponse>) => {
      const r = e.data
      if (tracing?.id === r.id) {
        setDetail({ ...tracing, data: r.ok && 'json' in r ? JSON.parse(r.json) : null })
        tracing = null
        return
      }
      if (checking?.id === r.id) {
        const { json } = checking
        checking = null
        const data: Check | null = r.ok && 'json' in r ? JSON.parse(r.json) : null
        setChecked({ json, data })
        return
      }
      if (!inFlight || r.id !== inFlight.id || (r.ok && 'json' in r)) return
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
      if (tracing) setDetail({ ...tracing, data: null })
      tracing = null
      if (checking) setChecked({ json: checking.json, data: null })
      checking = null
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

  // A new thermal result must reach this thread before its cached frames can be checked.
  const current = requested && result?.input === input && !computing ? requested : null
  useEffect(() => {
    if (current && checked?.json !== current) requestCheck.current(current)
  }, [current, checked])
  const check = checked?.json === current ? checked?.data : undefined
  const trace = detail?.json === current && detail?.minute === minute ? detail?.data : undefined
  useEffect(() => {
    if (!current || !check || minute === null || trace !== undefined) return
    const id = setTimeout(() => requestTrace.current({ json: current, minute }), 70)
    return () => clearTimeout(id)
  }, [current, check, minute, trace])
  return { result, computing, error, check, trace }
}
