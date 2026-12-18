/** Boundary of an orthogonal section minus the union of inward edge bands [m].
 * Split at each band endpoint so overlaps and disconnected remnants have no interior seams.
 */
export function zoneOutline(outline: Float64Array, setbacks: number[]) {
  const xs = new Set<number>(), ys = new Set<number>()
  const edges = setbacks.map((depth, i) => {
    const j = (i + 1) % setbacks.length
    const x = outline[2 * i], y = outline[2 * i + 1]
    const u = outline[2 * j], v = outline[2 * j + 1]
    const endX = u - Math.sign(v - y) * depth
    const endY = v + Math.sign(u - x) * depth
    xs.add(x).add(endX)
    ys.add(y).add(endY)
    return { x, y, u, v, left: Math.min(x, endX), right: Math.max(x, endX), bottom: Math.min(y, endY), top: Math.max(y, endY) }
  })
  const X = [...xs].sort((a, b) => a - b), Y = [...ys].sort((a, b) => a - b)
  const inside = (x: number, y: number) => {
    let inSection = false
    for (const e of edges) {
      if (x > e.left && x < e.right && y > e.bottom && y < e.top) return false
      if (e.x === e.u && x < e.x && (e.y > y) !== (e.v > y)) inSection = !inSection
    }
    return inSection
  }
  const cells = X.slice(1).map((u, i) => Y.slice(1).map((v, j) => inside((X[i] + u) / 2, (Y[j] + v) / 2)))
  let d = ''
  cells.forEach((column, i) => column.forEach((kept, j) => {
    if (!kept) return
    const x = X[i], y = Y[j], u = X[i + 1], v = Y[j + 1]
    if (!cells[i - 1]?.[j]) d += `M${x} ${y}V${v}`
    if (!cells[i + 1]?.[j]) d += `M${u} ${y}V${v}`
    if (!column[j - 1]) d += `M${x} ${y}H${u}`
    if (!column[j + 1]) d += `M${x} ${v}H${u}`
  }))
  return d
}
