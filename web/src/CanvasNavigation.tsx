import { useEffect, useRef, useState } from 'react'
import { CanvasTools } from './CanvasTools'

type Point = { x: number; y: number }
export type View = Point & { zoom: number }
const center = { x: 0, y: 0 }
const initial = { ...center, zoom: 1 }

/** Map the previous gesture midpoint to the new one, in pixels relative to the canvas center. */
export function moveView(view: View, zoom: number, from = center, to = from): View {
  zoom = Math.min(5, Math.max(.4, zoom))
  const ratio = zoom / view.zoom
  return { zoom, x: to.x + (view.x - from.x) * ratio, y: to.y + (view.y - from.y) * ratio }
}

function gesture([a, b = a]: Point[]) {
  return {
    point: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
    distance: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)),
  }
}

export function useCanvasNavigation(frame: React.RefObject<HTMLDivElement | null>, enabled: boolean, template: string) {
  const [view, setView] = useState(initial)
  const [hand, setHand] = useState(false)
  const [space, setSpace] = useState(false)
  const [dragging, setDragging] = useState(false)
  const pointers = useRef(new Map<number, Point>())
  const moving = hand || space
  const zoomBy = (factor: number) => setView(v => moveView(v, v.zoom * factor))
  const fit = () => setView(initial)

  useEffect(() => {
    const node = frame.current
    if (!enabled || !node) return
    const points = pointers.current
    function cancel() {
      points.clear()
      setDragging(false)
      setSpace(false)
    }
    function keyDown(e: KeyboardEvent) {
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || document.querySelector('dialog[open]')) return
      if (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable]')) return
      switch (e.key.toLowerCase()) {
        case 'h': setHand(true); break
        case 'v': setHand(false); break
        case 'f': fit(); break
        case '+': case '=': zoomBy(1.25); break
        case '-': zoomBy(.8); break
        case ' ':
          if (e.target instanceof Element && e.target.closest('button, [role=button]') && !node?.matches(':hover')) return
          setSpace(true)
          break
        default: return
      }
      e.preventDefault()
    }
    function keyUp(e: KeyboardEvent) {
      if (e.key === ' ') setSpace(false)
    }
    function wheel(e: WheelEvent) {
      if (!e.deltaY || !(e.target instanceof Element) || e.target.closest('input, button, .model-mesh')) return
      e.preventDefault()
      const anchor = relativePoint(e, node!)
      const factor = Math.exp(-e.deltaY * (e.deltaMode ? .05 : .003))
      setView(v => moveView(v, v.zoom * factor, anchor))
    }
    node.addEventListener('wheel', wheel, { passive: false })
    window.addEventListener('keydown', keyDown)
    window.addEventListener('keyup', keyUp)
    window.addEventListener('blur', cancel)
    return () => {
      node.removeEventListener('wheel', wheel)
      window.removeEventListener('keydown', keyDown)
      window.removeEventListener('keyup', keyUp)
      window.removeEventListener('blur', cancel)
      cancel()
      fit()
    }
  }, [enabled, frame, template])

  function down(e: React.PointerEvent<HTMLDivElement>) {
    if (e.button !== 0 || !(e.target instanceof Element) || e.target.closest('button, .model-anchor, .model-mesh, .canvas-tools')) return
    const points = pointers.current
    if (points.size >= 2 || (!moving && e.pointerType !== 'touch')) return
    points.set(e.pointerId, relativePoint(e, e.currentTarget))
    if (!moving && points.size === 1) return
    e.preventDefault()
    for (const id of points.keys()) e.currentTarget.setPointerCapture(id)
    setDragging(true)
  }

  function move(e: React.PointerEvent<HTMLDivElement>) {
    const points = pointers.current
    if (!points.has(e.pointerId) || !e.currentTarget.hasPointerCapture(e.pointerId)) return
    const before = gesture([...points.values()])
    points.set(e.pointerId, relativePoint(e, e.currentTarget))
    const after = gesture([...points.values()])
    setView(v => moveView(v, v.zoom * after.distance / before.distance, before.point, after.point))
  }

  function end(e: React.PointerEvent) {
    if (pointers.current.delete(e.pointerId) && !pointers.current.size) setDragging(false)
  }

  return {
    view,
    events: {
      onPointerDown: down, onPointerMove: move, onPointerUp: end, onPointerCancel: end,
      onDoubleClick: (e: React.MouseEvent) => {
        if (e.target instanceof Element && !e.target.closest('button, [role=button], .model-anchor, .model-mesh, line')) fit()
      },
      'data-pan': dragging ? 'dragging' : moving ? 'ready' : undefined,
    },
    tools: <CanvasTools moving={moving} select={setHand} zoom={view.zoom} zoomBy={zoomBy}
      reset={() => setView(v => moveView(v, 1))} fit={fit} />,
  }
}

function relativePoint(e: { clientX: number; clientY: number }, node: HTMLElement) {
  const rect = node.getBoundingClientRect()
  return { x: e.clientX - rect.left - rect.width / 2, y: e.clientY - rect.top - rect.height / 2 }
}
