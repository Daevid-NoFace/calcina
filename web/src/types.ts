/** Section exposed to fire. Lengths in mm, duration in min. */
export interface SolverInput {
  b: number
  h: number
  faces: { bottom: boolean; top: boolean; left: boolean; right: boolean }
  duration: number
}

export interface SolverRequest {
  id: number
  input: SolverInput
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
export type SolverResult = Omit<SolverOk, 'id' | 'ok'> & { input: SolverInput }
