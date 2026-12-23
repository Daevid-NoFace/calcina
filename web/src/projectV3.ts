import type { Row, Stirrups } from './reinforcement'

export type FireCurve = 'iso834' | 'astm_e119'
export const fireName: Record<FireCurve, string> = { iso834: 'ISO 834', astm_e119: 'ASTM E119' }

export type Gfrp = {
  type: 'gfrp'
  /** Design tensile strength at 20 °C [MPa]. */
  f_fu_mpa: number
  /** Elastic modulus at 20 °C [MPa]. */
  e_f_mpa: number
  model?: 'bisby' | 'saafi'
  /** Glass transition temperature [°C]. */
  t_g_c?: number
}
export type Material = { type: 'steel' } | Gfrp
type Element = { material?: Material }
export type Layout = {
  bottom?: (Row & Element)[]
  top?: (Row & Element)[]
  stirrups?: Stirrups & Element & { f_fb_mpa?: number }
}

function withMaterial<T extends Element>(element: T) {
  return { ...element, material: element.material ?? { type: 'steel' as const } }
}

/** Upgrade validated legacy layouts without changing the open project's rows. */
export function projectV3<T extends { fire: FireCurve; reinforcement?: Layout }>(project: T) {
  const r = project.reinforcement
  const reinforcement: Layout | undefined = r && {
    ...r,
    ...(r.bottom && { bottom: r.bottom.map(withMaterial) }),
    ...(r.top && { top: r.top.map(withMaterial) }),
    ...(r.stirrups && { stirrups: withMaterial(r.stirrups) }),
  }
  return { ...project, version: 3, reinforcement }
}

/** Cross-element copies exclude glass transition and bent-portion strength. */
export function sharedProperties({ f_fu_mpa, e_f_mpa, model = 'bisby' }: Gfrp): Gfrp {
  return { type: 'gfrp', f_fu_mpa, e_f_mpa, model }
}

/** Only prefill a new row when every longitudinal GFRP source agrees. */
export function rowPrefill(layout: Layout): Gfrp | undefined {
  const sources = [...layout.bottom ?? [], ...layout.top ?? []]
    .map(row => row.material).filter((m): m is Gfrp => m?.type === 'gfrp')
  const first = sources[0]
  if (!first) return
  const same = sources.every(m => m.f_fu_mpa === first.f_fu_mpa && m.e_f_mpa === first.e_f_mpa
    && (m.model ?? 'bisby') === (first.model ?? 'bisby') && m.t_g_c === first.t_g_c)
  if (same) return { ...first, model: first.model ?? 'bisby' }
}
