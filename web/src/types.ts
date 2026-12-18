export interface SolverRequest {
  id: number
  /** Project JSON (see the wasm `simulate`). */
  input: string
  kind?: 'simulate'
}

export type MechanicalRequest = Omit<SolverRequest, 'kind'> & (
  | { kind: 'check' }
  | { kind: 'trace', minute: number }
)

export type MechanicalResponse = SolverErr | {
  id: number
  ok: true
  kind: MechanicalRequest['kind']
  json: string
}

export interface SolverOk {
  id: number
  ok: true
  /** Node coordinates [m], flat x,y. */
  nodes: Float64Array
  /** Node ids, 3 per triangle. */
  triangles: Uint32Array
  /** Section vertices [m], flat x,y in edge order. */
  outline: Float64Array
  /** Exposure per outline edge: 0 fire, 1 ambient, 2 adiabatic. */
  exposure: Uint8Array
  minutes: number
  /** (minutes+1)·n_nodes nodal temperatures [°C], minute-major. */
  frames: Float32Array
  /** Depth [mm] of the 500 °C isotherm per minute; NaN = none. */
  d500: Float32Array
}

export interface SolverErr {
  id: number
  ok: false
  error: string
}

export type SolverResponse = SolverOk | SolverErr

/** A successful reply plus the input it was computed for. */
export type SolverResult = Omit<SolverOk, 'id' | 'ok'> & { input: string }
