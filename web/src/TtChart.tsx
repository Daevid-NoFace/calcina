import { fireName } from './projectV3'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { EChartsType } from 'echarts/core'
import { barLabel } from './reinforcement'
import { useLang, useT } from './i18n'
import { isSlab } from './edges'
import { PIN_COLORS, pinLabel, type Pin } from './pins'
import { series } from './tt'
import { useThermalText } from './thermalText'
import type { SolverResult } from './types'
import { useWorkspace } from './Workspace'

/** Fetch the chart only when a visible workspace has a result and at least one pin. */
const loadEcharts = () => import('./echartsSetup')

type Props = { r: SolverResult; pins: Pin[]; minute: number; seek: (minute: number) => void; selected?: number }

function Chart({ r, pins, minute, selected, seek }: Props) {
  const t = useT()
  const { lang } = useLang()
  const { compact } = useWorkspace()
  const tpl = isSlab(r.input) ? t.ttPointY : t.ttPoint
  const box = useRef<HTMLDivElement>(null)
  const chart = useRef<EChartsType | null>(null)
  const [ready, setReady] = useState(false)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    let dead = false
    let ro: ResizeObserver | undefined
    void loadEcharts().then((echarts) => {
      if (dead || !box.current) return
      chart.current = echarts.init(box.current)
      ro = new ResizeObserver(() => chart.current?.resize())
      ro.observe(box.current)
      setReady(true)
    }, () => {
      if (!dead) setFailed(true)
    })
    return () => {
      dead = true
      ro?.disconnect()
      chart.current?.dispose()
      chart.current = null
    }
  }, [])

  const curves = useMemo(() => pins.flatMap(p => {
    const values = series(r.frames, r, r.minutes, p.x / 1000, p.y / 1000)
    return values ? [{ p, values }] : []
  }), [pins, r])
  const option = useMemo(() => {
    const { minutes } = r
    const gas = r.metadata.gas_c.map((value, m) => [m, value])
    const line = { type: 'line', showSymbol: false, animation: false }
    const grid = { show: true, lineStyle: { color: '#d6dfed' } }
    const axis = { type: 'value', min: 0, splitLine: grid, axisLine: { show: false } }
    const label = { color: '#595e69', fontSize: 11, hideOverlap: true }
    const marker = { silent: true, symbol: 'none', label: { show: false }, lineStyle: { color: '#4c5264', type: 'dotted', width: 1.5 } }
    return {
      animation: false,
      textStyle: { fontFamily: getComputedStyle(document.body).fontFamily },
      grid: { left: compact ? 48 : 62, right: compact ? 32 : 44, top: 12, bottom: 26 },
      tooltip: {
        trigger: 'axis', confine: true, renderMode: 'richText',
        axisPointer: { label: { formatter: ({ value }: { value: unknown }) => `${Math.round(Number(value))} min` } },
        valueFormatter: (v: unknown) => Number(v).toLocaleString(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + ' °C',
      },
      xAxis: {
        ...axis, max: minutes, interval: Math.max(1, Math.ceil(minutes / 4)),
        axisLabel: { ...label, formatter: (v: number) => v === minutes ? v + ' min' : String(v) },
      },
      yAxis: { ...axis, max: Math.max(1200, Math.ceil(r.metadata.gas_c[minutes] / 300) * 300), interval: 300, axisLabel: { ...label, formatter: String } },
      series: [
        {
          ...line, id: 'gas', name: t.ttGas.replace('{fire}', fireName[r.metadata.fire]), data: gas, color: '#595e69', lineStyle: { type: 'dashed', width: 1.5 },
          markLine: { ...marker, data: [{ yAxis: 500 }] },
        },
        ...curves.map(({ p, values }) => ({
          ...line, id: 'pin' + p.id, name: p.bar ? barLabel(p.bar, t.editor) : pinLabel(tpl, p),
          color: PIN_COLORS[p.color], lineStyle: { width: p.id === selected ? 2.5 : 1.5 },
          data: values.map((v, m) => [m, v]),
        })),
        { ...line, id: 'now', data: [], markLine: { ...marker, data: [] } },
        ...curves.map(({ p }) => ({
          type: 'line', id: 'marker' + p.id, data: [], silent: true, symbol: 'circle', symbolSize: p.id === selected ? 8 : 5,
          color: PIN_COLORS[p.color], itemStyle: { borderWidth: 1, borderColor: '#fff' }, tooltip: { show: false },
        })),
      ],
    }
  }, [r, curves, selected, compact, t, tpl, lang])

  useEffect(() => {
    if (ready) chart.current?.setOption(option, true)
  }, [ready, option])

  // During playback only the cursor and marker positions change.
  useEffect(() => {
    if (ready) chart.current?.setOption({ series: [
      { id: 'now', markLine: { data: [{ xAxis: minute }] } },
      ...curves.map(({ p, values }) => ({ id: 'marker' + p.id, data: [[minute, values[minute]]] })),
    ] })
  }, [ready, option, minute, curves])

  if (failed) return <p role="alert">{t.ttLoadError}</p>
  return <div ref={box} role="img" className="thermal-plot"
    aria-label={`${t.ttTitle}: ${pins.map((p) => p.bar ? barLabel(p.bar, t.editor) : pinLabel(tpl, p)).join('; ')}`}
    onClick={e => {
      const rect = e.currentTarget.getBoundingClientRect()
      const xy = [e.clientX - rect.left, e.clientY - rect.top]
      if (!chart.current?.containPixel({ gridIndex: 0 }, xy)) return
      const [m] = chart.current.convertFromPixel({ gridIndex: 0 }, xy)
      seek(m)
    }} />
}

export function TtChart(props: Props) {
  const { minute, pins, selected } = props
  const { compact } = useWorkspace()
  const s = useThermalText()
  const t = useT()
  return <section className="thermal-history" aria-label={s.history}>
    <h3>{s.history}<span>{minute} min · °C</span></h3>
    {pins.length ? <>
      <Chart {...props} />
      <ul>
        <li><i className="thermal-dash" />{fireName[props.r.metadata.fire]}</li>
        {pins.map(p => <li key={p.id} className={p.id === selected ? 'is-selected' : undefined}>
          <i className="thermal-dot" style={{ background: PIN_COLORS[p.color] }} />{s.pinName(p, compact)}
        </li>)}
        <li><i className="thermal-dash thermal-dots" />500 °C</li>
      </ul>
    </> : <p>{t.ttEmpty}</p>}
  </section>
}
