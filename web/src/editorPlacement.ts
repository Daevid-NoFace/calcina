type Size = Pick<DOMRect, 'width' | 'height'>
type Box = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>
const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max))

/** Position the modal in viewport pixels and draw the leader in dialog-local pixels. */
export function placeEditor(section: Box, anchor: Box, panel: Size, viewport: Size, stirrups = false) {
  if (viewport.width <= 700) return
  const gap = 22, margin = 14
  const x = (anchor.left + anchor.right) / 2
  const y = (anchor.top + anchor.bottom) / 2
  const rightSpace = viewport.width - section.right
  const leftSpace = section.left
  const needed = panel.width + gap + margin
  const preferLeft = x < (section.left + section.right) / 2 - 1
  // When neither side fits the entire section, protect the selected bar.
  const leftSide = Math.max(leftSpace, rightSpace) < needed
    ? x > viewport.width / 2
    : leftSpace >= needed && (preferLeft || rightSpace < needed)
  const direction = leftSide ? -1 : 1
  const left = clamp(leftSide ? section.left - gap - panel.width : section.right + gap,
    margin, viewport.width - panel.width - margin)
  const edge = leftSide ? left + panel.width : left
  const near = leftSide ? anchor.left : anchor.right
  const far = leftSide ? anchor.right : anchor.left
  const start = stirrups ? (direction * (edge - near) >= 18 ? near : far) : x
  const distance = direction * (edge - start)
  if (distance < 18 || y < 0 || y > viewport.height) return

  // Route the leader away from the rest of the row and its axis dimension.
  const up = y >= (section.top + section.bottom) / 2
  const offset = (up ? -1 : 1) * Math.min(58, distance / 2)
  const top = clamp(y + offset - (up ? panel.height - 44 : 44), margin, viewport.height - panel.height - margin)
  const endY = clamp(y + offset - top, 20, panel.height - 20)
  const endX = edge - left
  const dy = endY - (y - top)
  const dx = direction * Math.min(Math.max(16, Math.abs(dy)), distance - 6)
  const radius = stirrups ? 2 : (anchor.right - anchor.left) / 2 + 3
  const fraction = Math.min(1, radius / Math.hypot(dx, dy))
  const path = `M${start - left + dx * fraction} ${y - top + dy * fraction} L${start - left + dx} ${endY} H${endX}`
  return { left, top, endX, endY, path }
}
