import { useLang, useT } from './i18n'
import { equilibrium, step } from './mechanicsData'
import { numberFor, reference, steelSum, tex } from './mathFormat'
import { input, type Format, type FlexureTrace, type ReportRow, type Trace } from './reportData'
import type { Report } from './report'
import { Calculation, Interpolation } from './ReportMath'
import { ShearCalculation } from './ShearCalculation'
import './derivation.css'

function Zones({ f, fmt }: { f: FlexureTrace; fmt: Format }) {
  const d = useT().report,
    n = numberFor(useLang().lang)
  const profiles = f.steps
    .filter((s) => s.quantity === 'zone_mean_concrete_factor')
    .map((mean) => {
      const edge = input(mean, 'edge')!
      const steps = f.steps.filter((s) => input(s, 'edge') === edge)
      return {
        edge,
        mean,
        factors: steps.filter((s) => s.quantity === 'zone_concrete_factor'),
        ref: step(steps, 'zone_reference_concrete_factor'),
        raw: step(steps, 'zone_raw_setback'),
        applied: step(steps, 'zone_applied_setback'),
      }
    })
  const governing = step(f.steps, 'governing_concrete_factor')
  const profile = profiles.find((p) => p.edge === input(governing, 'edge')) ?? profiles[0]
  if (!profile) return null
  const { mean, factors, ref, raw } = profile
  const count = factors.length
  return (
    <>
      <h4>
        {d.edge} {profile.edge + 1} · B.2
      </h4>
      {factors[0] && <Interpolation source={factors[0]} symbol="k_{c,1}" />}
      <Calculation
        source={mean}
        why={d.profiles}
        formula={tex`k_{c,m}=\frac{1-0.2/n}{n}\sum_{i=1}^{n}k_{c,i}`}
        substitution={tex`\frac{1-${n(0.2)}/${count}}{${count}}\left(${factors.map((s) => n(s.value)).join('+')}\right)`}
        result={tex`k_{c,m}=${n(mean.value, 6)}`}
      />
      {ref && <Interpolation source={ref} symbol="k_{c,M}" />}
      {raw && (
        <Calculation
          source={raw}
          why={d.setbacks}
          formula={tex`a_{z,0}=w(1-k_{c,m}/k_{c,M})`}
          substitution={tex`${n(input(raw, 'profile_width_m')! * 1000)}\left(1-\frac{${n(mean.value, 6)}}{${n(input(raw, 'k_c_m'), 6)}}\right)`}
          result={tex`a_{z,0}=${n(raw.value * 1000, 3)}\,\mathrm{mm}`}
        />
      )}
      <p>
        {d.generalization} {input(profile.applied, 'unheated_20c_exception') === 1 && d.cold}
      </p>
      <div className="scroll-table">
        <table>
          <thead>
            <tr>
              <th>{d.edge}</th>
              <th>Tᴹ [°C]</th>
              <th>kᴹ</th>
              <th>kₘ</th>
              <th>{d.setback} [mm]</th>
            </tr>
          </thead>
          <tbody>
            {profiles.map((p) => (
              <tr key={p.edge}>
                <th>{p.edge + 1}</th>
                <td>{fmt(p.ref?.interpolation?.temperature_c, 1)}</td>
                <td>{fmt(p.ref?.value, 5)}</td>
                <td>{fmt(p.mean.value, 5)}</td>
                <td>{p.applied ? fmt(p.applied.value * 1000, 2) : '—'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  )
}

function Bending({
  f,
  row,
  fmt,
  forceUnit,
}: {
  f: FlexureTrace
  row: ReportRow
  fmt: Format
  forceUnit: string
}) {
  const t = useT(),
    d = t.report,
    n = numberFor(useLang().lang)
  const get = (q: string) => step(f.steps, q)
  const area = get('retained_concrete_area')
  const groups = f.steps
    .filter((s) => s.quantity === 'bar_area')
    .map((s) => {
      const i = input(s, 'bar')
      const bar = f.steps.filter((v) => input(v, 'bar') === i)
      return {
        area: s,
        k: step(bar, 'steel_strength_factor')!,
        ke: step(bar, 'steel_modulus_factor')!,
        e: step(bar, 'reduced_steel_modulus')!,
        fy: step(bar, 'reduced_steel_yield_strength')!,
        strain: step(bar, 'bar_strain')!,
        stress: step(bar, 'bar_stress')!,
        force: step(bar, 'bar_force')!,
      }
    })
  const balance = equilibrium(f, groups.length)
  const block = get('concrete_block_stress'),
    depth = get('neutral_axis_depth'),
    lambda = get('compression_block_depth')
  const c = get('concrete_force'),
    residual = get('force_residual'),
    moment = get('bending_resistance')
  const reduction =
    row.method === 'zones' ? (
      <Zones f={f} fmt={fmt} />
    ) : (
      area && (
        <Calculation
          source={area}
          why={d.retained}
          formula={tex`A_r=\int_{T\le500\,^\circ\mathrm C}dA`}
          substitution={tex`${n(area.value, 8)}\,\mathrm{m^2}\times10^6\,\mathrm{mm^2/m^2}`}
          result={tex`A_r=${n(area.value * 1e6, 2)}\,\mathrm{mm^2}`}
        />
      )
    )
  if (
    !balance ||
    !block ||
    !depth ||
    !lambda ||
    !c ||
    !residual ||
    !moment ||
    !get('room_temperature_steel_modulus') ||
    !get('steel_characteristic_strength') ||
    !get('compression_block_area') ||
    groups.some((b) => !b.k || !b.ke || !b.e || !b.fy)
  )
    return (
      <>
        {reduction}
        {row.capacity != null && (
          <p>
            M (Rd,fi) · {fmt(row.capacity)} {row.unit}
          </p>
        )}
        <p className="notice">
          {f.resistance.status === 'indeterminate'
            ? d.equilibrium
            : f.resistance.status === 'calculated'
              ? d.partialMath
              : d.loss}
        </p>
      </>
    )
  // Prefer an active strength interpolation over a plateau. Never assume a fourth bar exists.
  const index = Math.max(
    0,
    groups.findIndex(
      (b) => b.k.interpolation && b.k.interpolation.factors[0] !== b.k.interpolation.factors[1],
    ),
  )
  const b = groups[index],
    bar = balance.steel[index]
  const mm = (v: number) => n(v * 1000)
  const mpa = (v: number) => n(v / 1e6, 5)
  const { steel, concrete } = balance
  const signs = f.bending === 'sagging' ? '-' : '+'
  const unit = tex`\,\mathrm{${forceUnit}}`
  return (
    <>
      {reduction}
      <Calculation
        source={block}
        why={d.blockStress}
        formula={tex`\sigma_c=f_{ck}\,k_c\,\eta`}
        substitution={tex`${mpa(input(block, 'f_ck_pa')!)}\cdot ${n(input(block, 'concrete_factor'), 6)}\cdot ${n(get('concrete_narrowing_factor')?.value)}`}
        result={tex`\sigma_c=${mpa(block.value)}\,\mathrm{MPa}`}
      />
      <p>
        {d.solve} {d.axis} = {fmt(depth.value * 1000, 3)} mm.{' '}
        {f.convergence && (
          <>
            {d.iterations} · {f.convergence.iterations} · {d.tolerance} · {f.convergence.relative_tolerance}
          </>
        )}
      </p>
      <Calculation
        source={lambda}
        why={d.block}
        formula={tex`a_c=\lambda x`}
        substitution={tex`${n(get('block_depth_factor')?.value)}\cdot ${mm(depth.value)}`}
        result={tex`a_c=${mm(lambda.value)}\,\mathrm{mm}`}
      />
      <Calculation
        source={c}
        why={d.compression}
        formula={tex`C=\sigma_c A_c`}
        substitution={tex`${mpa(block.value)}\cdot ${n(get('compression_block_area')!.value * 1e6, 3)}/1000`}
        result={tex`C=${n(c.value / 1000, 3)}${unit}`}
      />
      <h4>
        {d.barExample} · {index + 1} · {d.curve} {input(b.k, 'curve')}
      </h4>
      <p>
        {d.selection} {input(b.k, 'reverted_to_curve_3') === 1 && d.reverted}
      </p>
      <Calculation
        source={b.area}
        why={d.areaBar}
        formula={tex`A_s=\pi\phi^2/4`}
        substitution={tex`\pi\cdot ${mm(input(b.area, 'diameter_m')!)}^2/4`}
        result={tex`A_s=${n(b.area.value * 1e6, 3)}\,\mathrm{mm^2}`}
      />
      <Interpolation source={b.k} symbol="k_{s,T}" />
      <Interpolation source={b.ke} symbol="k_{E,T}" />
      <Calculation
        source={b.e}
        why={d.material}
        formula={tex`E_T=k_{E,T} E_s`}
        substitution={tex`${n(b.ke.value, 6)}\cdot ${mpa(get('room_temperature_steel_modulus')!.value)}`}
        result={tex`E_T=${mpa(b.e.value)}\,\mathrm{MPa}`}
      />
      <Calculation
        source={b.fy}
        why={d.material}
        formula={tex`f_{y,T}=k_{s,T} f_{yk}`}
        substitution={tex`${n(b.k.value, 6)}\cdot ${mpa(get('steel_characteristic_strength')!.value)}`}
        result={tex`f_{y,T}=${mpa(b.fy.value)}\,\mathrm{MPa}`}
      />
      <Calculation
        source={b.strain}
        why={d.compatibility}
        formula={tex`\varepsilon_s=\varepsilon_{cu}(1-a/x)`}
        substitution={tex`${n(concrete.strain)}\left(1-\frac{${mm(bar.arm)}}{${mm(depth.value)}}\right)`}
        result={tex`\varepsilon_s=${n(bar.strain, 8)}`}
      />
      <Calculation
        source={b.stress}
        why={d.plastic}
        formula={tex`\sigma_s=\max(-f_{y,T},\min(E_T\varepsilon_s,f_{y,T}))`}
        substitution={tex`\max(-${mpa(b.fy.value)},\min(${mpa(b.e.value)}\cdot ${n(bar.strain, 8)},${mpa(b.fy.value)}))`}
        result={tex`\sigma_s=${mpa(bar.stress)}\,\mathrm{MPa}`}
      />
      <Calculation
        source={b.force}
        why={d.steelForce}
        formula={tex`F_s=\sigma_s A_s`}
        substitution={tex`${mpa(bar.stress)}\cdot ${n(b.area.value * 1e6, 3)}/1000`}
        result={tex`F_s=${n(bar.force / 1000, 3)}${unit}`}
      />
      <div className="scroll-table">
        <table>
          <caption>{d.allBars}</caption>
          <thead>
            <tr>
              {[
                t.editor.bar,
                'T [°C]',
                d.curve,
                'kₛ',
                'kᴇ',
                'A [mm²]',
                'E [MPa]',
                'fᵧ [MPa]',
                'ε [‰]',
                'σ [MPa]',
                'F [' + forceUnit + ']',
                d.arm + ' [mm]',
              ].map((h) => (
                <th key={h}>{h}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {groups.map((g, i) => (
              <tr key={i} className={index === i ? 'selected' : ''}>
                <th>{i + 1}</th>
                <td>{fmt(g.k.interpolation?.temperature_c, 1)}</td>
                <td>{input(g.k, 'curve')}</td>
                <td>{fmt(g.k.value, 4)}</td>
                <td>{fmt(g.ke.value, 4)}</td>
                <td>{fmt(g.area.value * 1e6, 2)}</td>
                <td>{fmt(g.e.value / 1e6, 1)}</td>
                <td>{fmt(g.fy.value / 1e6)}</td>
                <td>{fmt(g.strain.value * 1000, 3)}</td>
                <td>{fmt(g.stress.value / 1e6)}</td>
                <td>{fmt(g.force.value / 1000)}</td>
                <td>{fmt(steel[i].arm * 1000, 2)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <h4>{d.D}</h4>
      <Calculation
        source={residual}
        why={d.solve}
        formula={tex`R=C+\sum_i F_i`}
        substitution={
          n(concrete.force, 6) +
          '+' +
          steelSum(
            steel,
            n,
            (s) => s.force,
            (s) => n(s.force, 6),
          )
        }
        result={tex`R=${n(residual.value, 8)}\,\mathrm{${forceUnit === 'kN' ? 'N' : 'N/m'}}`}
      />
      {f.convergence &&
        [concrete, ...steel].some((b) => b.force !== 0) &&
        input(residual, 'relative_force_residual') != null && (
          <Calculation
            source={residual}
            why={d.tolerance}
            formula={tex`r=\frac{|R|}{C+\sum_i |F_i|}\leq \delta`}
            substitution={tex`\frac{${n(Math.abs(residual.value), 8)}}{${
              n(Math.abs(concrete.force), 6) +
              '+' +
              steelSum(
                steel,
                n,
                (s) => Math.abs(s.force),
                (s) => n(Math.abs(s.force), 6),
              )
            }}`}
            result={tex`r=${n(input(residual, 'relative_force_residual'), 6)}\leq ${n(f.convergence.relative_tolerance)}`}
          />
        )}
      <Calculation
        source={moment}
        why={d.momentSum}
        formula={tex`M_{Rd,fi}=${signs}\left(C a_C+\sum_i F_i a_i\right)`}
        substitution={tex`${signs}\left(${n(concrete.force / 1000, 5)}\cdot ${n(concrete.arm, 6)}+${steelSum(
          steel,
          n,
          (s) => (s.force * s.arm) / 1000,
          (s) => tex`${n(s.force / 1000, 5)}\cdot ${n(s.arm, 6)}`,
        )}\right)`}
        result={tex`M_{Rd,fi}=${n(moment.value / 1000, 2)}\,\mathrm{kN\cdot m${row.unit.endsWith('/m') ? '/m' : ''}}`}
      />
    </>
  )
}

function Utilization({ row, source }: { row: ReportRow; source?: FlexureTrace['steps'][number] }) {
  const n = numberFor(useLang().lang),
    d = useT().report
  const c = row.comparison
  if (!source || !c || c.ratio == null || !c.capacity) return null
  return (
    <Calculation
      source={source}
      why={d.utilization}
      formula={tex`\eta=\left|\frac{E_{d,fi}}{R_{d,fi}}\right|\times 100\%`}
      substitution={tex`\left|\frac{${n(c.action)}}{${n(c.capacity, 5)}}\right|\times 100\%`}
      result={tex`\eta=${n(c.ratio * 100, 2)}\,\%`}
    />
  )
}

function TraceDetails({ steps }: { steps: FlexureTrace['steps'] }) {
  const t = useT(),
    { lang } = useLang()
  const format = new Intl.NumberFormat(lang, { maximumSignificantDigits: 8 })
  return (
    <details className="trace-details">
      <summary className="cursor-pointer font-semibold text-accent">
        {t.report.trace} · {steps.length}
      </summary>
      <div className="scroll-table">
        <table>
          <tbody>
            {steps.map((s, i) => {
              const key = input(s, 'bar') ?? input(s, 'edge')
              const rating = input(s, 'class_min')
              return (
                <tr key={i}>
                  <th>
                    {t.trace[s.quantity]} {key != null && '#' + (key + 1)} {rating && 'R' + rating}{' '}
                    {input(s, 'leg') && 'P' + input(s, 'leg')} {input(s, 'zone') && '· ' + input(s, 'zone')}
                  </th>
                  <td>
                    {format.format(s.value)} {s.unit}
                  </td>
                  <td>{reference(s, t.report.tableRef)}</td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    </details>
  )
}

export default function DerivationAnnex({
  report,
  trace,
  rows,
  fmt,
}: {
  report: Report
  trace?: Trace | null
  rows: ReportRow[]
  fmt: Format
}) {
  const t = useT(),
    d = t.report
  if (!rows.some(row => report.methods.includes(row.method))) return <p className="notice">{d.choose}</p>
  if (!trace || trace.minute !== report.minute)
    return <p role="status">{trace === null ? d.unavailable : t.computing}</p>
  const forceUnit = rows.find((row) => row.method === 'shear')!.unit
  return (
    <div className="worked">
      <p>{d.rounding}</p>
      {rows
        .filter((row) => report.methods.includes(row.method))
        .map((row) => {
          if (row.method === 'shear')
            return trace.shear.directions.map((s) => (
              <div className="mechanics-case" key={s.bending} id={'detail-worked-' + s.bending}>
                <h3>
                  {d.E} · {t.results[s.bending]}
                </h3>
                <ShearCalculation
                  direction={s}
                  flex={trace.isotherm500.find((f) => f.bending === s.bending)}
                  unit={forceUnit}
                  fmt={fmt}
                />
                {s.bending === trace.shear.point.governing && (
                  <Utilization row={row} source={step(s.steps, 'v_rd_s') ?? step(s.steps, 'v_rd_c')} />
                )}
                <TraceDetails steps={s.steps} />
              </div>
            ))
          const f = trace[row.method]?.find((f) => f.bending === row.direction)
          return (
            <div className="mechanics-case" key={row.key} id={'detail-worked-' + row.key}>
              <h3>
                {t.results[row.method]} · {t.results[row.direction!]}
              </h3>
              {row.method === 'zones' && <p>{d.compare}</p>}
              {f ? <Bending {...{ f, row, fmt, forceUnit }} /> : <p className="notice">{d.unavailable}</p>}
              {f && <Utilization row={row} source={step(f.steps, 'bending_resistance')} />}
              {f && <TraceDetails steps={f.steps} />}
            </div>
          )
        })}
    </div>
  )
}
