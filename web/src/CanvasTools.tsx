import { Icon } from './Icon'
import { useLang } from './i18n'

export function CanvasTools({ moving, select, zoom, zoomBy, reset, fit }: {
  moving: boolean; select: (hand: boolean) => void; zoom: number
  zoomBy: (factor: number) => void; reset: () => void; fit: () => void
}) {
  const { lang } = useLang()
  const es = lang === 'es'
  const label = (title: string) => ({ title, 'aria-label': title })
  const percent = Math.round(zoom * 100) + '%'
  return <div className="canvas-tools" role="group" aria-label={es ? 'Navegación del lienzo' : 'Canvas navigation'}>
    <button {...label(es ? 'Seleccionar (V)' : 'Select (V)')} aria-pressed={!moving} onClick={() => select(false)}><Icon name="pointer" /></button>
    <button {...label(es ? 'Mover (H o espacio)' : 'Pan (H or Space)')} aria-pressed={moving} onClick={() => select(true)}><Icon name="hand" /></button>
    <hr />
    <button {...label(es ? 'Acercar (+)' : 'Zoom in (+)')} disabled={zoom >= 5} onClick={() => zoomBy(1.25)}><Icon name="plus" /></button>
    <button {...label(percent + (es ? ' · Restablecer escala' : ' · Reset zoom'))} onClick={reset}>{percent}</button>
    <button {...label(es ? 'Alejar (−)' : 'Zoom out (−)')} disabled={zoom <= .4} onClick={() => zoomBy(.8)}><Icon name="minus" /></button>
    <hr />
    <button {...label(es ? 'Encajar sección (F)' : 'Fit section (F)')} onClick={fit}><Icon name="fit" /></button>
  </div>
}
