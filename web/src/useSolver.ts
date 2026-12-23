import type { AciTrace } from './AciReport'
import type { AciCheck } from './AciPanel'
import type { Trace } from './reportData'
import { useCallback, useEffect, useRef, useState } from 'react'
import type { Check } from './resistance'
import type { MechanicalRequest, MechanicalResponse, SolverRequest, SolverResponse, SolverResult } from './types'

const DEBOUNCE_MS = 300

/**
 * Runs the solver in a worker. Input changes are debounced; only one thermal request
 * is ever in flight, and the latest input waits as `pending` (coalescing).
 * The last valid result is kept while computing or when `input` is null.
 */
export function useSolver(input: string | null, requested: string | null, minute: number | null = null, fields?: string) {
  type TraceKey = { json: string; minute: number }
  const [detail, setDetail] = useState<(TraceKey & { data: Trace | AciTrace | null }) | null>(null)
  const requestTrace = useRef<(key: TraceKey) => void>(() => {})
  const requestCheck = useRef<(json: string, fields?: string) => void>(() => {})
  const [checked, setChecked] = useState<{ json: string; fields?: string; data: Check | AciCheck | null; error?: string } | null>(null)
  const [result, setResult] = useState<SolverResult | null>(null)
  const [computing, setComputing] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const enqueue = useRef<(i: string) => void>(() => {})
  const dispatch = useRef<(input: string, request: string | number) => Promise<string>>(async () => { throw new Error('Worker unavailable') })
  const compare = useCallback((input: string, request: string | number) => dispatch.current(input, request), [])
  const hasResult = useRef(false)

  useEffect(() => {
    let worker: Worker
    let nextId = 0
    const jobs = new Map<number, { resolve: (value: string) => void; reject: (error: Error) => void }>()
    dispatch.current = (input, request) => new Promise((resolve, reject) => {
      const id = ++nextId
      jobs.set(id, { resolve, reject })
      const message: MechanicalRequest = typeof request === 'number'
        ? { id, input, minute: request, kind: 'trace' }
        : { id, input, request, kind: 'compare' }
      worker.postMessage(message)
    })
    function stop() {
      worker.terminate()
      for (const job of jobs.values()) job.reject(new Error('Worker stopped'))
      jobs.clear()
    }
    let tracing: (TraceKey & { id: number }) | null = null
    requestTrace.current = key => {
      tracing = { ...key, id: ++nextId }
      worker.postMessage({ id: tracing.id, input: key.json, minute: key.minute, kind: 'trace' } satisfies MechanicalRequest)
    }
    let checking: { id: number; json: string; fields?: string } | null = null
    requestCheck.current = (json, fields) => {
      if (checking?.json === json && checking.fields === fields) return
      checking = { id: ++nextId, json, fields }
      worker.postMessage({ id: checking.id, input: json, fields, kind: 'check' } satisfies MechanicalRequest)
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
      const job = jobs.get(r.id)
      if (job) {
        jobs.delete(r.id)
        if (r.ok && 'json' in r) job.resolve(r.json)
        else job.reject(new Error(r.ok ? 'Invalid comparison' : r.error))
        return
      }
      if (tracing?.id === r.id) {
        setDetail({ ...tracing, data: r.ok && 'json' in r ? JSON.parse(r.json) : null })
        tracing = null
        return
      }
      if (checking?.id === r.id) {
        const { json, fields } = checking
        checking = null
        const data: Check | AciCheck | null = r.ok && 'json' in r ? JSON.parse(r.json) : null
        setChecked({ json, fields, data, error: !r.ok ? r.error : 'json' in r ? r.fieldError : undefined })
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
      stop()
      if (tracing) setDetail({ ...tracing, data: null })
      tracing = null
      if (checking) setChecked({ json: checking.json, fields: checking.fields, data: null })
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
    return stop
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
    if (current && (checked?.json !== current || checked.fields !== fields)) requestCheck.current(current, fields)
  }, [current, checked, fields])
  const response = checked?.json === current && checked?.fields === fields ? checked : undefined
  const data = response?.data
  const aci = data && 'flexure' in data ? data : undefined
  const check = data && 'flexure' in data ? undefined : data
  const rawTrace = detail?.json === current && detail?.minute === minute ? detail?.data : undefined
  const trace = rawTrace && 'aci' in rawTrace ? undefined : rawTrace
  const aciTrace = rawTrace && 'aci' in rawTrace ? rawTrace : undefined
  useEffect(() => {
    if (!current || (!check && !aci) || minute === null || rawTrace !== undefined) return
    const id = setTimeout(() => requestTrace.current({ json: current, minute }), 70)
    return () => clearTimeout(id)
  }, [current, check, aci, minute, rawTrace])
  return { result, computing, error, check, trace, aci, aciTrace, traceFailed:rawTrace===null, compare, checkError: response?.error }
}
