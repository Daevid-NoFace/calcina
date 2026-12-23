import { useRef, useState } from 'react'
import { csv, download } from './comparison'
import { useLang } from './i18n'

type Line = { label: string; values: (number | null)[]; demand?: boolean }
type Props = {
  title: string
  axis: string
  x: number[]
  lines: Line[]
  selected: number
  select: (i: number) => void
  rows: unknown[][]
  survived?: boolean[]
}

export function ComparisonPlot({ title, axis, x, lines, selected, select, rows, survived }: Props) {
  const ref = useRef<SVGSVGElement>(null)
  const es = useLang().lang === 'es'
  const [failed, setFailed] = useState(false)
  const values = lines.flatMap((l) => l.values.filter((v): v is number => v != null))
  const lo = Math.min(0, ...values),
    hi = Math.max(0, ...values) || (lo ? 0 : 1)
  const left = Math.min(...x),
    right = Math.max(...x)
  const X = (i: number) => (right === left ? 312 : 64 + (496 * (x[i] - left)) / (right - left))
  const Y = (v: number) => 262 - (194 * (v - lo)) / (hi - lo)
  const colors = ['#0065cf', '#007e70', '#d65d13', '#95430f']
  async function save(format: string) {
    setFailed(false)
    const name = 'calcina-' + title.replace(/[^a-z0-9]+/gi, '-')
    if (format === 'csv') return download(name + '.csv', new Blob([csv(rows)], { type: 'text/csv;charset=utf-8' }))
    const svg = new Blob([new XMLSerializer().serializeToString(ref.current!)], { type: 'image/svg+xml' })
    if (format === 'svg') return download(name + '.svg', svg)
    const url = URL.createObjectURL(svg)
    try {
      const image = new Image()
      image.src = url
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = 1800
      canvas.height = 930
      canvas.getContext('2d')!.drawImage(image, 0, 0, 1800, 930)
      canvas.toBlob((blob) => (blob ? download(name + '.png', blob) : setFailed(true)))
    } catch {
      setFailed(true)
    } finally {
      URL.revokeObjectURL(url)
    }
  }
  return (
    <div className="comparison-plot">
      <svg
        ref={ref}
        viewBox="0 0 600 310"
        width="600"
        height="310"
        role="img"
        aria-label={title}
        fontFamily="system-ui,sans-serif"
        fontSize="13"
        fill="#263752"
        onClick={(e) => {
          const point = new DOMPoint(e.clientX, e.clientY).matrixTransform(e.currentTarget.getScreenCTM()!.inverse())
          select(x.reduce((best, _, i) => (Math.abs(X(i) - point.x) < Math.abs(X(best) - point.x) ? i : best), 0))
        }}
      >
        <rect width="600" height="310" fill="white" />
        <text className="export-title" x="12" y="20" fontWeight="600" fontSize="16">
          {title}
        </text>
        {lines.map(({ label, demand }, i) => (
          <g key={i} transform={'translate(' + (14 + 146 * i) + ' 44)'}>
            <path d="M0 0h24" stroke={colors[i]} strokeWidth="3" strokeDasharray={demand ? '5 3' : undefined} />
            <text x="29" y="4">
              {label}
            </text>
          </g>
        ))}
        {[0, 1, 2, 3, 4].map((i) => {
          const val = lo + (i * (hi - lo)) / 4
          return (
            <g key={i}>
              <path d={'M64 ' + Y(val) + 'h496'} stroke="#d7e1ef" />
              <text x="57" y={Y(val) + 4} textAnchor="end">
                {Number(val.toPrecision(4))}
              </text>
              {(!i || left !== right) && (
                <text x={left === right ? 312 : 64 + 124 * i} y="282" textAnchor="middle">
                  {Number((left + (i * (right - left)) / 4).toPrecision(5))}
                </text>
              )}
            </g>
          )
        })}
        <text x="312" y="303" textAnchor="middle">
          {axis}
        </text>
        <path d={'M' + X(selected) + ' 62v201'} stroke="#8194ae" />
        {lines.map(({ values, demand }, j) => (
          <g key={j} stroke={colors[j]} fill={colors[j]}>
            <path
              d={values
                .map((v, i) =>
                  v == null || survived?.[i]
                    ? ''
                    : (i && values[i - 1] != null && !survived?.[i - 1] ? 'L' : 'M') + X(i) + ' ' + Y(v),
                )
                .join(' ')}
              strokeWidth="2.5"
              strokeDasharray={demand ? '7 4' : undefined}
              fill="none"
            />
            {!demand &&
              values.map((v, i) =>
                v == null || (!survived && i !== selected && i % Math.ceil(x.length / 7)) ? null : (
                  <g
                    key={i}
                    transform={'translate(' + X(i) + ' ' + Y(v) + ') scale(' + (i === selected ? 1.6 : 1) + ')'}
                    stroke="white"
                  >
                    {survived?.[i] ? (
                      <path d="M0 -7L6 4H-6Z" />
                    ) : j ? (
                      <path d="M0 -5L5 0L0 5L-5 0Z" />
                    ) : (
                      <circle r="4" />
                    )}
                  </g>
                ),
              )}
          </g>
        ))}
      </svg>
      <div className="compare-tools">
        {['csv', 'png', 'svg'].map((f) => (
          <button key={f} className="model-link" onClick={() => void save(f)}>
            {f.toUpperCase()}
          </button>
        ))}
      </div>
      {failed && <p role="alert">{es ? 'Error al exportar' : 'Export failed'}</p>}
    </div>
  )
}
