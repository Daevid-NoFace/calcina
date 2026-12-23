import type { ReactNode } from 'react'

export function Grid({ head, rows }: { head: string[]; rows: ReactNode[][] }) {
  return (
    <div className="scroll-table">
      <table>
        <thead>
          <tr>
            {head.map((h, i) => (
              <th key={i}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, i) => (
            <tr key={i}>
              {row.map((v, j) => (
                <td key={j} data-label={head[j]}>
                  {v ?? '—'}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

type Line = { label: string; data: (number | null)[]; dashed?: boolean }
export function History({
  title,
  lines,
  x,
  markers,
}: {
  title: string
  lines: Line[]
  x?: number[]
  markers?: boolean[]
}) {
  const xs = x ?? lines[0].data.map((_, i) => i)
  const values = lines.flatMap((l) => l.data.filter((v): v is number => v != null))
  const lo = Math.min(0, ...values),
    hi = Math.max(0, ...values) || (lo ? 0 : 1)
  const left = Math.min(...xs),
    right = Math.max(...xs)
  const X = (i: number) => (right === left ? 348 : 68 + (560 * (xs[i] - left)) / (right - left))
  const Y = (v: number) => 194 - (138 * (v - lo)) / (hi - lo)
  const palette = ['#045da8', '#00776c', '#be5018', '#7840ad']
  return (
    <svg
      role="img"
      aria-label={title}
      viewBox="0 0 680 226"
      style={{ width: '100%', height: 'auto' }}
      fill="#1e334e"
      fontSize="13"
    >
      <text x="12" y="16" fontWeight="bold">
        {title}
      </text>
      {[0, 1, 2, 3, 4].map((i) => {
        const n = lo + ((hi - lo) * i) / 4
        return (
          <g key={i}>
            <path d={'M68 ' + Y(n) + 'h560'} stroke="#d7dfeb" />
            <text x="61" y={Y(n) + 4} textAnchor="end">
              {+n.toPrecision(4)}
            </text>
            {(!i || left !== right) && (
              <text x={left === right ? 348 : 68 + 140 * i} y="216" textAnchor="middle">
                {+(left + ((right - left) * i) / 4).toPrecision(5)}
              </text>
            )}
          </g>
        )
      })}
      {lines.map(({ data, label, dashed }, j) => (
        <g key={j} fill={palette[j]}>
          <text x={14 + 164 * j} y="38">
            {label}
          </text>
          <path
            d={data
              .map((v, i) =>
                v == null || markers?.[i]
                  ? ''
                  : (i && data[i - 1] != null && !markers?.[i - 1] ? 'L' : 'M') + X(i) + ' ' + Y(v),
              )
              .join(' ')}
            fill="none"
            stroke={palette[j]}
            strokeWidth="2"
            strokeDasharray={dashed ? '6 4' : undefined}
          />
          {data.map((v, i) =>
            v == null ? null : markers?.[i] ? (
              <path key={i} d={'M' + X(i) + ' ' + (Y(v) - 5) + 'l5 8h-10Z'} />
            ) : data[i - 1] == null && data[i + 1] == null ? (
              <circle key={i} cx={X(i)} cy={Y(v)} r="3" />
            ) : null,
          )}
        </g>
      ))}
    </svg>
  )
}
