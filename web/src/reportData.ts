import type { useT } from './i18n'
import {
  comparisons,
  directions,
  moment,
  shear,
  type Check,
  type Comparison,
  type Direction,
} from './resistance'
import type { Report } from './report'

export type Step = {
  clause: string
  interpolation?: {
    temperature_c: number
    evaluated_c: number
    temperatures_c: [number, number]
    factors: [number, number]
    value: number
  }
  unit: string
  quantity: keyof ReturnType<typeof useT>['trace']
  value: number
  inputs: { quantity: string; value: number }[]
}
export type FlexureTrace = {
  bending: Direction
  steps: Step[]
  convergence: { iterations: number; relative_tolerance: number; initial_depth_m: [number, number] } | null
  resistance: Check['isotherm500']['points'][number][Direction]
  retained_contours_m: number[][][] | null
  compression_contours_m: number[][][] | null
}
export type Trace = {
  minute: number
  isotherm500: FlexureTrace[]
  zones: FlexureTrace[] | null
  shear: {
    point: Check['shear']['points'][number]
    directions: { bending: Direction; outcome: string | object; resistance_n: number | null; steps: Step[] }[]
  }
}

export function input(step: Step | undefined, name: string) {
  return step?.inputs.find((i) => i.quantity === name)?.value
}

export type ReportRow = {
  key: string
  method: Comparison['method']
  direction?: Direction
  capacity: number | null
  comparison?: Comparison
  unit: string
}

/** Separate capacities from checks. Never apply the load to the opposite face. */
export function reportRows(check: Check, minute: number, selection: Report['directions'], slab: boolean) {
  const checks = comparisons(check, minute)
  const rows: ReportRow[] = []
  for (const direction of directions(selection, check)) {
    for (const method of ['isotherm500', 'zones'] as const) {
      if (!check[method]) continue
      const { points, demand } = check[method]
      rows.push({
        key: method + direction,
        method,
        direction,
        capacity: moment(points[minute][direction]),
        comparison:
          demand.status === 'checked' && demand.bending === direction
            ? checks.find((c) => c.method === method)
            : undefined,
        unit: slab ? 'kN·m/m' : 'kN·m',
      })
    }
  }
  rows.push({
    key: 'shear',
    method: 'shear',
    capacity: shear(check.shear.points[minute].resistance_n),
    comparison: checks.find((c) => c.method === 'shear'),
    unit: slab ? 'kN/m' : 'kN',
  })
  return rows
}

export function legSamples(trace: Trace) {
  return trace.shear.directions.flatMap(({ bending, steps }) =>
    steps
      .filter((s) => s.quantity === 'leg_contribution')
      .map((s) => ({
        bending,
        leg: input(s, 'leg'),
        x: input(s, 'p_x_m'),
        y: input(s, 'p_y_m'),
        temperature: input(s, 'temperature_c'),
      })),
  )
}
export type Format = (value: number | null | undefined, digits?: number) => string

export function outcomeMessage(outcome: string | object, t: ReturnType<typeof useT>) {
  if (typeof outcome !== 'string') return t.report.equilibrium
  if (outcome === 'slab_lateral_exposure') return t.results.unsupported
  if (outcome === 'no_concrete') return t.report.loss
  if (outcome === 'negative_cover' || outcome === 'point_outside_mesh' || outcome === 'no_tension_steel')
    return t.report[outcome]
  return ''
}

/** Read the temperature used by the core, including for a mixed layout. */
export function governingBar(directions: {steps:{quantity:string;value:number;inputs:{quantity:string;value:number}[]}[]}[] | undefined, index:number) {
  for (const {steps} of directions ?? []) {
    const sample = steps.find(s=>s.quantity==='bar_temperature' && s.inputs.some(v=>v.quantity==='bar' && v.value===index))
    if (sample) return sample.value
  }
}
