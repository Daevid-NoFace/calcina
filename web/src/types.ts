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
  nx: number
  ny: number
  minutes: number
  /** (minutes+1)·(nx+1)·(ny+1) nodal temperatures [°C], minute-major. */
  frames: Float32Array
  /** Isotherm segments [m], flat [x1,y1,x2,y2,…]. */
  iso: Float32Array
  /** minutes+2 start indices into `iso`. */
  isoOffsets: Uint32Array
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
