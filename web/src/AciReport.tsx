import { governingBar } from './reportData'
import { Fragment } from 'react'
import { useLang, useT } from './i18n'
import type { AciCheck } from './AciPanel'
import type { Bar } from './reinforcement'
import { faces } from './reinforcement'
import { moment, shear } from './resistance'
import { reportDirections } from './report'
import type { Report } from './report'
import { timeLabel } from './comparison'
import { Grid, History } from './ReportDataViews'

type Step = {
  quantity: string
  value: number
  unit: string
  clause: string
  inputs: { quantity: string; value: number }[]
}
type Direction = {
  bending: 'sagging' | 'hogging'
  steps: Step[]
  limit_state?: string
  convergence?: { initial_depth_m: number[]; iterations: number; relative_tolerance: number; max_iterations: number }
}
export type AciTrace = { aci: Direction[]; shear?: { directions: Direction[] } | null }
type Props = { data: AciCheck; report: Report; bars: Bar[]; trace?: AciTrace; slab: boolean; part: string }
const num = (x?: number | null, digits = 2) => (x == null ? '—' : x.toFixed(digits))
const precise = (x: number) => Number(x.toPrecision(8))
const limit = (s: string | undefined, es: boolean) =>
  s === 'gfrp_rupture'
    ? es
      ? 'Rotura GFRP'
      : 'GFRP rupture'
    : s === 'concrete_crushing'
      ? es
        ? 'Aplastamiento del hormigón'
        : 'Concrete crushing'
      : (s?.replaceAll('_', ' ') ?? '—')

function Steps({ dir }: { dir: Direction }) {
  const t = useT(),
    es = useLang().lang === 'es'
  const labels: Record<string, string> = {
    ...t.trace,
    gfrp_strength_factor: 'kf',
    gfrp_modulus_factor: 'kE',
    reduced_gfrp_tensile_strength: 'f_fu,θ = kf · f_fu',
    reduced_gfrp_modulus: 'E_f,θ = kE · E_f',
    gfrp_rupture_strain: 'ε_fu,θ = f_fu,θ / E_f,θ',
    bar_force: 'F = σ · A',
    force_residual: 'ΣF',
    bending_resistance: 'M = Σ(F · z)',
    v_n: 'Vn = Vc + Vf',
    neutral_axis_depth: 'c',
  }
  const forces = dir.steps.filter((s) => s.quantity === 'bar_force' || s.quantity === 'concrete_force')
  const residual = dir.steps.find((s) => s.quantity === 'force_residual')
  function inputs(s: Step) {
    const bar = s.inputs.find((i) => i.quantity === 'bar')?.value
    const get = (q: string) =>
      dir.steps.find((step) => step.quantity === q && step.inputs.some((i) => i.quantity === 'bar' && i.value === bar))
        ?.value
    const factors: Record<string, (number | undefined)[]> = {
      bar_force: [get('bar_stress'), get('bar_area')],
      reduced_gfrp_tensile_strength: [
        get('gfrp_strength_factor'),
        s.inputs.find((i) => i.quantity === 'design_f_fu_pa')?.value,
      ],
      reduced_gfrp_modulus: [get('gfrp_modulus_factor'), s.inputs.find((i) => i.quantity !== 'bar')?.value],
    }
    const pair = factors[s.quantity]
    if (bar != null && pair?.every((v): v is number => v != null))
      return (es ? 'Barra ' : 'Bar ') + (bar + 1) + ' · ' + pair.map(precise).join(' × ')
    return s.inputs
      .map((i) =>
        i.quantity === 'bar' ? (es ? 'Barra ' : 'Bar ') + (i.value + 1) : i.quantity + ' = ' + precise(i.value),
      )
      .join(' · ')
  }
  const c = dir.convergence
  return (
    <>
      {c && (
        <p>
          {es ? 'Equilibrio' : 'Equilibrium'} · c ∈ [{c.initial_depth_m.map((x) => num(x * 1000, 3)).join(', ')}] mm ·{' '}
          {c.iterations}/{c.max_iterations} {es ? 'iteraciones' : 'iterations'} · ε = {c.relative_tolerance} ·{' '}
          {limit(dir.limit_state, es)}
        </p>
      )}
      {residual && forces.length > 0 && (
        <p>
          ΣF = {forces.map((s) => '(' + s.value.toPrecision(14) + ')').join(' + ')} ≈ {precise(residual.value)} N
        </p>
      )}
      <Grid
        head={[
          es ? 'Magnitud' : 'Quantity',
          es ? 'Datos de entrada (SI)' : 'Inputs (SI)',
          es ? 'Resultado' : 'Result',
          es ? 'Referencia' : 'Reference',
        ]}
        rows={dir.steps.map((s) => [
          labels[s.quantity] ?? s.quantity.replaceAll('_', ' '),
          inputs(s),
          precise(s.value) + ' ' + s.unit,
          s.clause,
        ])}
      />
    </>
  )
}

export function AciReport({ data, report, bars, trace, slab, part }: Props) {
  const t = useT(),
    es = useLang().lang === 'es',
    m = report.minute
  const cycle = data.flexure.parametric_limits
  const dirs = reportDirections(report.directions, data.actions.m_ed_fi_knm)
  const suffix = slab ? '/m' : ''
  const table = data.flexure.points
  const shearPoints = data.shear?.points
  const v = shearPoints?.[m]?.resistance_n
  const rows = faces.flatMap((face) =>
    data.anchorage[face].map((r) => ({ ...r, label: t.editor[face] + ' ' + (r.row + 1) })),
  )
  const tg = (r: (typeof rows)[number]) =>
    r.status === 'reached'
      ? (es ? 'Tg alcanzada' : 'Tg reached') + ' · ' + r.first_minute + ' min'
      : r.status === 'below_tg'
        ? es
          ? 'Por debajo de Tg'
          : 'Below Tg'
        : es
          ? 'Sin evaluar'
          : 'Unevaluated'
  const missing = es
    ? 'Cortante sin evaluar. Falta la resistencia de doblado f_fb.'
    : 'Shear unevaluated. Missing bend strength f_fb.'
  const direction = (d: string) => (d === 'sagging' ? 'M+' : 'M−')
  const ends = ['start', 'end'] as const
  const name = (k: 'start' | 'end') => (k === 'start' ? (es ? 'Inicio' : 'Start') : es ? 'Fin' : 'End')
  if (part === 'summary')
    return (
      <>
        <h2>ACI 440.11-22 · {m} min</h2>
        <Grid
          head={[t.results.method, t.results.action, t.results.capacity, es ? 'Fallo' : 'Failure']}
          rows={[
            ...dirs.map((d) => [
              direction(d) + ' [kN·m' + suffix + ']',
              !data.actions.m_ed_fi_knm || d === (data.actions.m_ed_fi_knm > 0 ? 'sagging' : 'hogging')
                ? num(data.actions.m_ed_fi_knm)
                : '—',
              num(moment(table[m][d])),
              data.actions.m_ed_fi_knm && d === (data.actions.m_ed_fi_knm > 0 ? 'sagging' : 'hogging')
                ? timeLabel(data.times.flexure, es)
                : '—',
            ]),
            [
              'V [kN' + suffix + ']',
              num(data.actions.v_ed_fi_kn),
              num(v == null ? null : shear(v)),
              timeLabel(data.times.shear, es),
            ],
          ]}
        />
        {data.shear_error && <p className="notice">{missing}</p>}
        <p className="notice">
          {rows.map((r) => r.label + ' · ' + tg(r)).join(' / ')}.{' '}
          {es
            ? 'Tg no verifica la adherencia ni determina el fallo mecánico.'
            : 'Tg does not verify bond capacity or determine mechanical failure.'}
        </p>
      </>
    )
  if (part === 'C')
    return (
      <>
        <Grid
          head={[t.editor.bar, 'x [mm]', 'y [mm]', 'T [°C]', ...(cycle ? ['T* [°C]'] : [])]}
          rows={bars.map((b, i) => [i + 1, num(b.x), num(b.y), num(data.bar_temperatures_c[m][i], 1), ...(cycle ? [num(governingBar(trace?.aci,i),1)] : [])])}
        />
        <h3>{es ? 'Anclajes · temperaturas observadas' : 'Anchorages · observed temperatures'}</h3>
        {rows.map((r) => (
          <Fragment key={r.label}>
            <h4>
              {r.label} · Tg {num(r.t_g_c, 1)} °C · {tg(r)}
            </h4>
            <Grid
              head={[
                es ? 'Extremo' : 'End',
                es ? 'Cobertura' : 'Coverage',
                'Tmax [°C]',
                es ? 'Primera T ≥ Tg [min]' : 'First T ≥ Tg [min]',
              ]}
              rows={ends.map((k) => {
                const all = r[k].hottest,
                  values = all.flatMap((v) => (v ? [v.temperature_c] : []))
                return [
                  name(k),
                  values.length + '/' + all.length,
                  values.length ? num(Math.max(...values), 1) : '—',
                  r[k].first_reached_min ?? '—',
                ]
              })}
            />
            <History
              title={r.label + ' · °C / min'}
              lines={[
                ...ends.map((k) => ({ label: name(k), data: r[k].hottest.map((v) => v?.temperature_c ?? null) })),
                ...(r.t_g_c == null ? [] : [{ label: 'Tg', data: table.map(() => r.t_g_c), dashed: true }]),
              ]}
            />
          </Fragment>
        ))}
        <p>
          {es
            ? 'Los huecos indican campos ausentes. No se interpola el primer alcance de Tg.'
            : 'Gaps mark missing fields. First attainment of Tg is not interpolated.'}
        </p>
      </>
    )
  if (part === 'D')
    return (
      <>
        <History
          title={'M [kN·m' + suffix + '] / min'}
          lines={dirs.map((d) => ({ label: direction(d), data: table.map((p) => moment(p[d])) }))}
        />
        {trace?.aci
          .filter((d) => dirs.includes(d.bending))
          .map((d) => (
            <Fragment key={d.bending}>
              <h3>
                {direction(d.bending)} · {limit(d.limit_state, es)}
              </h3>
              <Grid
                head={[t.editor.bar, cycle ? 'T* [°C]' : 'T [°C]', 'kf', 'kE', 'σ [MPa]', 'F [kN]']}
                rows={bars.map((_, i) => {
                  const get = (q: string) =>
                    d.steps.find((s) => s.quantity === q && s.inputs.some((v) => v.quantity === 'bar' && v.value === i))
                      ?.value
                  const stress = get('bar_stress'),
                    force = get('bar_force')
                  return [
                    i + 1,
                    num(cycle ? get('bar_temperature') : data.bar_temperatures_c[m][i], 1),
                    num(get('gfrp_strength_factor') ?? get('steel_strength_factor'), 4),
                    num(get('gfrp_modulus_factor') ?? get('steel_modulus_factor'), 4),
                    num(stress == null ? null : stress / 1e6),
                    num(force == null ? null : force / 1000),
                  ]
                })}
              />
            </Fragment>
          ))}
      </>
    )
  if (part === 'E')
    return shearPoints ? (
      <>
        <History
          title={'V [kN' + suffix + '] / min'}
          lines={[{ label: 'Vn', data: shearPoints.map((p) => shear(p.resistance_n)) }]}
        />
        <p>
          Vn = {num(v == null ? null : shear(v))} kN{suffix} · {shearPoints[m].governing ?? '—'}
        </p>
      </>
    ) : (
      <p>{missing}</p>
    )
  if (part === 'F' && trace)
    return (
      <>
        {trace.aci
          .filter((d) => dirs.includes(d.bending))
          .map((d) => (
            <div className="mechanics-case" key={d.bending}>
              <h3>
                {direction(d.bending)} · {m} min
              </h3>
              <Steps dir={d} />
            </div>
          ))}
        {trace.shear?.directions.map((d) => (
          <div className="mechanics-case" key={d.bending}>
            <h3>
              V · {direction(d.bending)} · {m} min
            </h3>
            <Steps dir={d} />
          </div>
        ))}
        {!trace.shear && <p>{missing}</p>}
      </>
    )
  return null
}
