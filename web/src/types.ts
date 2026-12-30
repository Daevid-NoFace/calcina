import type { FireCurve } from './projectV3'

export interface SolverRequest {
  id: number
  /** Project JSON (see the wasm `simulate`). */
  input: string
  kind?: 'simulate'
}

export type MechanicalRequest = Omit<SolverRequest, 'kind'> & (
  | { kind: 'compare'; request: string }
  | { kind: 'check'; fields?: string }
  | { kind: 'trace', minute: number }
)

export type MechanicalResponse = SolverErr | {
  id: number
  ok: true
  kind: MechanicalRequest['kind']
  fieldError?: string
  json: string
}

/** Simulation.thermal_metadata(), in SI units except temperature [°C]. */
export interface ThermalMetadata {
  fire: FireCurve
  annex_a?: {
    gamma: number
    gamma_lim: number | null
    k: number
    gamma_heating: number
    t_lim_min: number
    t_vent_min: number
    t_star_max_h: number
    cooling_rate_c_per_min: number
    heating_equations: string
    cooling_equations: string
    peak_min: number
    peak_c: number
    cooling_end_min: number
    regime: 'fuel_controlled' | 'ventilation_controlled'
  }
  /** Gas temperature [°C] at each output minute, including zero. */
  gas_c: number[]
  ambient_c: number
  initial_c: number
  cell_x_range_m: number[]
  cell_y_range_m: number[]
  conductivity: string
  density_20_kg_m3: number
  emissivity: number
  exposed_h_w_m2_k: number
  unexposed_h_w_m2_k: number
  moisture_percent: number
  node_count: number
  triangle_count: number
  target_cell_m: number
  time_step_s: number
}

export interface SolverOk {
  metadata: ThermalMetadata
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
