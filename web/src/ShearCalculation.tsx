import { useLang, useT } from './i18n'
import { equilibrium, step } from './mechanicsData'
import { numberFor, steelSum, tex } from './mathFormat'
import { input, outcomeMessage, type FlexureTrace, type Format, type Trace } from './reportData'
import { Calculation, Interpolation } from './ReportMath'

export function ShearCalculation({
  direction,
  flex,
  unit,
  fmt,
}: {
  direction: Trace['shear']['directions'][number]
  flex?: FlexureTrace
  unit: string
  fmt: Format
}) {
  const t = useT(),
    d = t.report,
    n = numberFor(useLang().lang)
  const { steps, outcome, resistance_n } = direction
  const get = (q: string) => step(steps, q)
  const depth = get('effective_depth'),
    concrete = get('v_rd_c'),
    area = get('tension_area_anchorage_assumed_unverified')
  const h = get('effective_tension_height'),
    limit = get('v_rd_max'),
    ties = get('v_rd_s')
  const legs = steps.filter((s) => s.quantity === 'leg_contribution')
  const leg = legs[0]
  const areas = flex?.steps.filter((s) => s.quantity === 'bar_area') ?? []
  const balance = flex && equilibrium(flex, areas.length)
  const tension = balance?.steel.flatMap((b, i) =>
    b.strain < 0 ? [{ arm: b.arm, area: areas[i].value }] : [],
  )
  const mm = (v: number) => n(v * 1000)
  const result = (v: number) => tex`${n(v / 1000, 3)}\,\mathrm{${unit}}`
  const bw = input(concrete, 'tension_width_m'),
    rho = input(concrete, 'rho_l'),
    k = input(concrete, 'k'),
    fck = input(concrete, 'f_ck_mpa')
  const z = input(limit, 'z_m'),
    cot = input(limit, 'cot_theta'),
    spacing = input(ties, 'spacing_mm')
  const message = outcomeMessage(outcome, t)
  return (
    <>
      {message && <p className="notice">{message}</p>}
      {area && depth && tension?.length ? (
        <>
          <p>{d.anchorage}</p>
          <Calculation
            source={depth}
            why={d.depthMath}
            formula={tex`d=\frac{\sum_{\varepsilon_i<0} A_i a_i}{\sum_{\varepsilon_i<0} A_i}`}
            substitution={tex`\frac{${steelSum(
              tension,
              n,
              (b) => b.area * b.arm * 1e9,
              (b) => tex`${n(b.area * 1e6)}\cdot ${mm(b.arm)}`,
            )}}{${n(area.value * 1e6)}}`}
            result={tex`d=${mm(depth.value)}\,\mathrm{mm}`}
          />
        </>
      ) : null}
      {concrete && input(concrete, 'zero_tension_width_m') === 0 && (
        <Calculation
          source={concrete}
          why={d.zeroWidth}
          formula={tex`b_t=0\Rightarrow V_{Rd,c}=0`}
          substitution={tex`b_t=0\,\mathrm{mm}`}
          result={tex`V_{Rd,c}=${result(concrete.value)}`}
        />
      )}
      {depth && area && concrete && bw != null && k != null && rho != null && fck != null && (
        <>
          <Calculation
            source={concrete}
            why={d.ratioMath}
            formula={tex`\rho_l=\min\left(\frac{A_s}{b_t d},0.02\right),\quad k=\min(1+\sqrt{200/d},2)`}
            substitution={tex`\min\left(\frac{${n(area.value * 1e6)}}{${mm(bw)}\cdot ${mm(depth.value)}},${n(0.02)}\right),\quad\min(1+\sqrt{200/${mm(depth.value)}},2)`}
            result={tex`\rho_l=${n(rho, 7)},\quad k=${n(k, 6)}`}
          />
          <Calculation
            source={concrete}
            why={d.concreteMath}
            formula={tex`v_c=C_{Rd,c}k\sqrt[3]{100\rho_l f_{ck}},\quad v_{min}=0.035k^{3/2}\sqrt{f_{ck}}`}
            substitution={tex`${n(input(concrete, 'c_rd_c'))}\cdot ${n(k, 6)}\sqrt[3]{100\cdot ${n(rho, 7)}\cdot ${n(fck)}},\quad ${n(0.035)}\cdot ${n(k, 6)}^{3/2}\sqrt{${n(fck)}}`}
            result={tex`v_c=${n(input(concrete, 'stress_mpa'), 6)}\,\mathrm{MPa},\quad v_{min}=${n(input(concrete, 'v_min_mpa'), 6)}\,\mathrm{MPa}`}
          />
          <Calculation
            source={concrete}
            why={d.concrete}
            formula={tex`V_{Rd,c}=\max(v_c,v_{min})\,b_t d`}
            substitution={tex`\max(${n(input(concrete, 'stress_mpa'), 6)},${n(input(concrete, 'v_min_mpa'), 6)})\cdot ${mm(bw)}\cdot ${mm(depth.value)}/1000`}
            result={tex`V_{Rd,c}=${result(concrete.value)}`}
          />
        </>
      )}
      {outcome === 'concrete' && concrete && resistance_n != null && (
        <Calculation
          why={d.concreteOnly}
          source={concrete}
          formula="V_{Rd,fi}=V_{Rd,c}"
          substitution={result(concrete.value)}
          result={tex`V_{Rd,fi}=${result(resistance_n)}`}
        />
      )}
      {h && (
        <Calculation
          source={h}
          why={d.heightMath}
          formula={tex`h_{eff}=\min(2.5(h-d),(h-x)/3,h/2)`}
          substitution={tex`\min(${n(2.5)}\cdot ${mm(input(h, 'h_minus_d_m')!)},${mm(input(h, 'h_minus_x_m')!)}/3,${mm(input(h, 'height_m')!)}/2)`}
          result={tex`h_{eff}=${mm(h.value)}\,\mathrm{mm}`}
        />
      )}
      {limit && depth && z != null && cot != null && (
        <>
          <Calculation
            source={limit}
            why={d.leverMath}
            formula={tex`z=0.9d,\quad c=\cot\theta`}
            substitution={tex`${n(0.9)}\cdot ${mm(depth.value)},\quad \cot(${n(input(limit, 'theta_deg'))}^\circ)`}
            result={tex`z=${mm(z)}\,\mathrm{mm},\quad c=${n(cot, 6)}`}
          />
          <Calculation
            source={limit}
            why={d.limitMath}
            formula={tex`V_{Rd,max}=\frac{\alpha_{cw}b_w z\nu_1 f_{ck}}{\gamma_{c,fi}(c+1/c)},\quad \nu_1=0.6(1-f_{ck}/250)`}
            substitution={tex`\frac{${n(input(limit, 'alpha_cw'))}\cdot ${mm(input(limit, 'web_width_m')!)}\cdot ${mm(z)}\cdot ${n(input(limit, 'nu_1'))}\cdot ${n(input(limit, 'f_ck_mpa'))}}{${n(input(limit, 'gamma_c_fi'))}(${n(cot, 6)}+1/${n(cot, 6)})}/1000`}
            result={tex`V_{Rd,max}=${result(limit.value)}`}
          />
          {leg && ties && spacing != null && (
            <>
              <h4>
                {d.control} · P{input(leg, 'leg')} · {d.curve} {input(leg, 'curve')}
              </h4>
              <Interpolation source={leg} symbol="k_{s,T}" />
              <Calculation
                source={leg}
                why={d.legMath}
                formula={tex`V_i=\frac{A_i k_{s,T_i} f_{yk} z\cot\theta}{s\gamma_{s,fi}}`}
                substitution={tex`\frac{${n(input(leg, 'area_m2')! * 1e6)}\cdot ${n(input(leg, 'k_s'), 6)}\cdot ${n(input(leg, 'f_yk_pa')! / 1e6)}\cdot ${mm(z)}\cdot ${n(cot, 6)}}{${n(spacing)}\cdot ${n(input(leg, 'gamma_s_fi'))}}/1000`}
                result={tex`V_1=${result(leg.value)}`}
              />
              <div className="scroll-table">
                <table>
                  <thead>
                    <tr>
                      <th>P</th>
                      <th>T [°C]</th>
                      <th>kₛ</th>
                      <th>A [mm²]</th>
                      <th>V [{unit}]</th>
                    </tr>
                  </thead>
                  <tbody>
                    {legs.map((l) => (
                      <tr key={input(l, 'leg')}>
                        <th>{input(l, 'leg')}</th>
                        <td>{fmt(input(l, 'temperature_c'), 1)}</td>
                        <td>{fmt(input(l, 'k_s'), 5)}</td>
                        <td>{fmt(input(l, 'area_m2')! * 1e6, 3)}</td>
                        <td>{fmt(l.value / 1000, 3)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              {resistance_n != null && (
                <Calculation
                  source={ties}
                  why={d.shearMath}
                  formula={tex`V_{Rd,fi}=\min\left(\sum_i V_i,V_{Rd,max}\right)`}
                  substitution={tex`\min(${steelSum(
                    legs,
                    n,
                    (l) => l.value / 1000,
                    (l) => n(l.value / 1000, 5),
                  )},${n(limit.value / 1000, 5)})`}
                  result={tex`V_{Rd,s}=${result(ties.value)},\quad V_{Rd,fi}=${result(resistance_n)}`}
                />
              )}
            </>
          )}
        </>
      )}
      {resistance_n == null && !message && <p className="notice">{d.partialMath}</p>}
    </>
  )
}
