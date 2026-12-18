import { input, type FlexureTrace, type Step } from './reportData'

export function step(steps: Step[], name: string) {
  return steps.find((s) => s.quantity === name)
}

/** Reconstruct only solved states. Bar indices in the trace are zero-based.
 * Positions and arms [m], force [N], stress [Pa], strain dimensionless. */
export function equilibrium(f: FlexureTrace, count: number) {
  if (f.resistance.status !== 'calculated' || !count) return null
  const get = (name: string) => step(f.steps, name)
  const neutral = get('neutral_axis_depth')
  const face = input(neutral, 'compression_y_m')
  const depth = get('compression_block_depth')?.value
  const strain = get('ultimate_concrete_strain')?.value
  const stress = get('concrete_block_stress')?.value
  const concrete = get('concrete_force')
  const cy = input(concrete, 'centroid_y_m')
  if (
    !neutral ||
    face == null ||
    depth == null ||
    strain == null ||
    stress == null ||
    !concrete ||
    cy == null
  )
    return null
  const sign = f.bending === 'sagging' ? 1 : -1
  const arm = (y: number) => sign * (face - y)
  const indexed = Array.from({ length: count }, () => new Map<string, Step>())
  for (const s of f.steps) {
    const i = input(s, 'bar')
    if (i != null) indexed[i]?.set(s.quantity, s)
  }
  const steel = []
  const levels = new Map<number, number>()
  for (const bar of indexed) {
    const y = input(bar.get('bar_area'), 'y_m')
    const strain = bar.get('bar_strain')?.value
    const stress = bar.get('bar_stress')?.value
    const force = bar.get('bar_force')?.value
    if (y == null || strain == null || stress == null || force == null) return null
    steel.push({ y, strain, stress, force, arm: arm(y) })
    levels.set(y, (levels.get(y) ?? 0) + force)
  }
  return {
    face,
    axis: face - sign * neutral.value,
    limit: face - sign * depth,
    concrete: { y: cy, force: concrete.value, arm: arm(cy), strain, stress },
    steel,
    levels: Array.from(levels, ([y, force]) => ({ y, force })),
  }
}

/** Geometry of one conceptual panel. Preserve the calculated angle [degrees]. */
export function truss(steps: Step[]) {
  const strut = step(steps, 'v_rd_max')
  const theta = input(strut, 'theta_deg')
  const z = input(strut, 'z_m')
  if (theta == null || z == null || theta <= 0 || theta >= 90 || z <= 0) return null
  const slope = Math.tan((theta * Math.PI) / 180)
  const count = Math.max(1, Math.min(6, Math.round(3.2 * slope)))
  const pitch = Math.min(320 / count, 108 / slope)
  return { theta, z, pitch, count, rise: pitch * slope }
}
