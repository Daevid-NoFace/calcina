import { FireTrace, CoolingValidation } from './FireReport'
import { fireName, type FireCurve } from './projectV3'
import { useRef, useEffect, useState } from 'react'
import { HeatMap } from './HeatMap'
import { Plot } from './ResistancePanel'
import { COLORBAR_GRADIENT } from './field'
import { useT } from './i18n'
import type { useTracking } from './useTracking'
import { barLabel, type Bar } from './reinforcement'
import type { Report } from './report'
import { governingBar, outcomeMessage, legSamples, type Trace, type Format } from './reportData'
import type { Check } from './resistance'
import type { SolverResult } from './types'

export function ThermalAnnex({
  r,
  report,
  bars,
  tracking,
  seek,
  fmt,
}: {
  r: SolverResult
  report: Report
  bars: Bar[]
  tracking: ReturnType<typeof useTracking>
  seek: (m: number) => void
  fmt: Format
}) {
  const t = useT(),
    d = t.report,
    a = r.metadata
  const { minute } = report
  const { pins, curves } = tracking
  const map = useRef<HTMLDivElement>(null)
  const [maxWidth, setMaxWidth] = useState(180)
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) =>
      setMaxWidth(Math.max(100, Math.floor(entry.contentRect.width) - 112)),
    )
    observer.observe(map.current!)
    return () => observer.disconnect()
  }, [])
  const names = t.builder.brushShort
  const xy = (i: number) => [r.outline[i * 2], r.outline[i * 2 + 1]].map((v) => fmt(v * 1000, 1)).join(' / ')
  const range = (values: number[]) => [...new Set(values.map((v) => fmt(v * 1000, 2)))].join('–') + ' mm'
  return (
    <>
      <FireTrace metadata={a} fmt={fmt} />
      <h3>{d.mesh}</h3>
      <dl className="specs">
        {[
          [d.initial, fmt(a.initial_c, 1) + ' °C'],
          [names.ambient, fmt(a.ambient_c, 1) + ' °C'],
          ['h · ' + names.fire, a.exposed_h_w_m2_k + ' W/(m²·K)'],
          ['h · ' + names.ambient, a.unexposed_h_w_m2_k + ' W/(m²·K)'],
          ['ε', fmt(a.emissivity, 2)],
          [d.moisture, fmt(a.moisture_percent, 1) + ' %'],
          ['ρ (20 °C)', a.density_20_kg_m3 + ' kg/m³'],
          [d.conductivity, a.conductivity === 'ec2_lower_limit' ? d.lower : a.conductivity],
          [d.nodes, a.node_count],
          [d.triangles, a.triangle_count],
          [d.cell, fmt(a.target_cell_m * 1000, 1) + ' mm'],
          ['Δt', a.time_step_s + ' s'],
          ['Δx', range(a.cell_x_range_m)],
          ['Δy', range(a.cell_y_range_m)],
        ].map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <div className="scroll-table">
        <table>
          <caption>{d.edges}</caption>
          <thead>
            <tr>
              <th>#</th>
              <th>{d.from} (x / y)</th>
              <th>{d.to} (x / y)</th>
              <th>{d.exposure}</th>
            </tr>
          </thead>
          <tbody>
            {Array.from(r.exposure, (code, i) => (
              <tr key={i}>
                <th>{i + 1}</th>
                <td>{xy(i)}</td>
                <td>{xy((i + 1) % r.exposure.length)}</td>
                <td>{[names.fire, names.ambient, names.adiabatic][code]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <h3>
        {t.map} · {minute} min · {t.iso}
      </h3>
      <p>
        {d.thermalLimit} {t.spallingShort}
      </p>
      <div
        ref={map}
        role="img"
        aria-label={t.map}
        className="flex items-center justify-center gap-3 overflow-auto py-4"
      >
        <div inert>
          <HeatMap
            show500
            r={r}
            bars={bars}
            minute={minute}
            pins={pins}
            maxW={maxWidth}
            onBar={() => {}}
            onPin={() => {}}
          />
        </div>
        <div
          className="flex h-44 shrink-0 flex-col justify-between border-l-8 pl-2 text-xs"
          style={{ borderImage: COLORBAR_GRADIENT + ' 1' }}
        >
          {[1200, 900, 600, 300, 20].map((v) => (
            <span key={v}>{v} °C</span>
          ))}
        </div>
      </div>
      <Plot title={t.ttTitle} unit="°C" curves={curves} minute={minute} seek={seek} />
      {!report.pins.length && <p>{d.tracking}</p>}
      {report.pins.length !== curves.length - 1 && <p className="notice">{d.missing}</p>}
    </>
  )
}

export function ValidationAnnex({ fmt, fire }: { fmt: Format; fire: FireCurve }) {
  const t = useT(),
    d = t.report
  return (
    <>
      {typeof fire === 'object' && <CoolingValidation />}
      <p>{d.validation}</p>
      <div className="scroll-table">
        <table>
          <thead>
            <tr>
              {[d.case, d.points, d.error, d.bound].map((x) => (
                <th key={x}>{x}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            <tr>
              <th>
                {d.slab}
                <br />
                Fig. A.2 · 30–240 min
              </th>
              <td>54</td>
              <td>{fmt(9.7, 1)} °C</td>
              <td>&lt; {fmt(12.5, 1)} °C</td>
            </tr>
            <tr>
              <th>
                {d.beam}
                <br />
                Fig. A.7 / A.8 · 60, 90, 120 min
              </th>
              <td>49</td>
              <td>{fmt(23.8, 1)} °C</td>
              <td>&lt; 30 °C</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        {d.criterion} · |T − T<sub>ref</sub>| ≤ max(5 % T<sub>ref</sub>, 25 °C)
      </p>
      <h3>{d.references}</h3>
      <p>{fireName(fire)}{fire === 'iso834' && ' · EN 1991-1-2 §3.1'} · EN 1992-1-2:2004 &#167;3.3.3, A, B.1{typeof fire === 'string' && ', B.2'}, D</p>
      <p>
        {t.spallingShort} {d.notice}
      </p>
      <a href={t.badgeHref} target="_blank" rel="noreferrer">
        {d.data} ↗
      </a>
    </>
  )
}

export function TemperatureAnnex({
  bars,
  check,
  minute,
  trace,
  stirrups,
  fmt,
}: {
  bars: Bar[]
  check: Check
  minute: number
  trace?: Trace | null
  stirrups: boolean
  fmt: Format
}) {
  const t = useT(),
    d = t.report
  const legs = trace ? legSamples(trace) : []
  const mm = (v?: number) => fmt(v == null ? null : v * 1000, 1)
  return (
    <>
      <div className="scroll-table">
        <table>
          <thead>
            <tr>
              <th>{t.editor.bar}</th>
              <th>Ø [mm]</th>
              <th>x [mm]</th>
              <th>y [mm]</th>
              <th>T [°C]</th>
              {check.isotherm500.parametric_limits && <th>T* [°C]</th>}
            </tr>
          </thead>
          <tbody>
            {bars.map((bar, i) => (
              <tr key={bar.key}>
                <th>{barLabel(bar, t.editor)}</th>
                <td>{bar.diameter}</td>
                <td>{fmt(bar.x, 1)}</td>
                <td>{fmt(bar.y, 1)}</td>
                <td>{fmt(check.bar_temperatures_c[minute][i], 1)}</td>
                {check.isotherm500.parametric_limits && <td>{fmt(governingBar(trace?.isotherm500,i),1)}</td>}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <h3>{d.legs}</h3>
      {!stirrups ? (
        <p>{d.none}</p>
      ) : !trace ? (
        <p>{trace === null ? d.unavailable : t.computing}</p>
      ) : (
        <>
          {!!legs.length && (
            <div className="scroll-table">
              <table>
                <thead>
                  <tr>
                    <th>{t.results.direction}</th>
                    <th>P</th>
                    <th>x [mm]</th>
                    <th>y [mm]</th>
                    <th>T [°C]</th>
                  </tr>
                </thead>
                <tbody>
                  {legs.map((l) => (
                    <tr key={l.bending + String(l.leg)}>
                      <th>{t.results[l.bending]}</th>
                      <td>{l.leg}</td>
                      <td>{mm(l.x)}</td>
                      <td>{mm(l.y)}</td>
                      <td>{fmt(l.temperature, 1)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {trace.shear.directions
            .filter((s) => !legs.some((l) => l.bending === s.bending))
            .map((s) => (
              <p key={s.bending}>
                {t.results[s.bending]} · {d.noP} {outcomeMessage(s.outcome, t)}
              </p>
            ))}
        </>
      )}
    </>
  )
}
