/** JSON from Simulation.check(). Moments [N·m], forces [N], times [min]. */
export type Direction = 'sagging' | 'hogging'
export type Selection = 'auto' | Direction | 'both'
export type Failure =
  | { status: 'failed' | 'failed_heating' | 'failed_cooling'; minute: number }
  | { status: 'fire_not_completed'; through_min: number }
  | { status: 'survived'; through_min: number }
  | { status: 'indeterminate'; first_unknown_min: number }

type Moment = { status: 'calculated'; moment: number }
  | { status: 'no_tension_reinforcement' | 'no_concrete' | 'no_effective_concrete' | 'indeterminate' | 'slab_lateral_exposure' }
type Flexure = {
  parametric_limits?: { minimum_width_m: number | null; opening_ok: boolean; numerical_only: boolean }
  points: Array<Record<Direction, Moment> & { minute: number }>
  demand: { status: 'checked'; demand_knm: number; bending: Direction; failure: Failure; class_r_min: number | null; numerical_threshold_min?: number }
    | { status: 'no_demand' | 'zero_demand' | 'slab_lateral_exposure' }
}
export type Check = {
  /** Bar temperatures [°C] by minute and placement index. */
  bar_temperatures_c: number[][]
  isotherm500: Flexure
  zones: (Flexure & { setbacks_m: Array<number[] | null> }) | null
  shear: { points: Array<{ minute: number; governing: Direction | null; leg_temperatures: Record<Direction, number[] | null>; resistance_n: number | null }>; demand_kn: number | null; failure: Failure | null }
}

export function directions(selection: Selection, check: Check): Direction[] {
  const { demand } = check.isotherm500
  if (selection === 'auto' && demand.status === 'checked') return [demand.bending]
  return selection === 'auto' || selection === 'both' ? ['sagging', 'hogging'] : [selection]
}

/** Convert the core's signed resistance to kN·m. Zero and unknown are distinct. */
export function moment(value: Moment) {
  if (value.status === 'calculated') return value.moment / 1000
  if (value.status === 'no_tension_reinforcement' || value.status === 'no_concrete' || value.status === 'no_effective_concrete') return 0
  return null
}

export function shear(value: number | null) {
  return value == null ? null : value / 1000
}

export function utilization(action: number, capacity: number | null) {
  if (capacity === null) return null
  return capacity === 0 ? Infinity : Math.abs(action / capacity)
}

export interface Comparison {
  method: 'isotherm500' | 'zones' | 'shear'
  action: number
  capacity: number | null
  ratio: number | null
  failure: Failure
  rating?: number | null
  threshold?: number
}

/** Checks always use the direction of the action, independent of the displayed curves. */
export function comparisons(check: Check, minute: number): Comparison[] {
  const rows: Comparison[] = []
  for (const method of ['isotherm500', 'zones'] as const) {
    if (!check[method]) continue
    const { points, demand } = check[method]
    if (demand.status !== 'checked') continue
    const capacity = moment(points[minute][demand.bending])
    rows.push({ method, action: demand.demand_knm, capacity, ratio: utilization(demand.demand_knm, capacity),
      failure: demand.failure, rating: demand.class_r_min, threshold: demand.numerical_threshold_min })
  }
  const { demand_kn: action, points, failure } = check.shear
  if (action && failure) {
    const capacity = shear(points[minute].resistance_n)
    rows.push({ method: 'shear', action, capacity, ratio: utilization(action, capacity), failure })
  }
  return rows
}

type Leader = 'isotherm500' | 'shear' | 'both' | 'unknown'
export function governing(rows: Comparison[]) {
  const primary = rows.filter(row => row.method !== 'zones')
  const failed = primary.filter(row => 'minute' in row.failure)
  const first = Math.min(...failed.map(row => 'minute' in row.failure ? row.failure.minute : Infinity))
  const peak = Math.max(...primary.map(row => row.ratio ?? -Infinity))
  const leader = (matches: Comparison[]): Leader => {
    if (matches.length > 1) return 'both'
    return matches[0].method === 'shear' ? 'shear' : 'isotherm500'
  }
  // An unknown sample at k permits a crossing anywhere after the last known sample k-1.
  const uncertain = (!failed.length && primary.some(r => r.failure.status === 'fire_not_completed')) || primary.some(({ failure: f }) => f.status === 'indeterminate' && first > f.first_unknown_min - 1)
  const global: Leader | 'survived' = uncertain ? 'unknown' : !failed.length ? 'survived'
    : leader(failed.filter(row => 'minute' in row.failure && row.failure.minute === first))
  const instant = !primary.length || primary.some(row => row.ratio === null) ? 'unknown'
    : leader(primary.filter(row => row.ratio === peak))
  return { global, instant, partial: primary.length < 2, first, peak } as const
}
