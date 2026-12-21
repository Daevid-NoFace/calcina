import { Icon } from './Icon'
import { useT } from './i18n'
import { TimeSlot } from './Workspace'
import type { usePlayback } from './usePlayback'

export function Timeline({ minute, max, playing, toggle, seek, disabled }: ReturnType<typeof usePlayback> & { disabled?: boolean }) {
  const t = useT()
  return <TimeSlot>
    <div className="app-time" role="group" aria-label={t.time}>
      <button aria-label={t.shell.previous} disabled={disabled || minute <= 0} onClick={() => seek(minute - 1)}><Icon name="previous" /></button>
      <button aria-label={playing ? t.pause : t.play} disabled={disabled || !max} onClick={toggle}>
        <Icon name={playing ? 'pause' : 'play'} size={22} />
      </button>
      <button aria-label={t.shell.next} disabled={disabled || minute >= max} onClick={() => seek(minute + 1)}><Icon name="next" /></button>
      <div>
        <input aria-label={t.time} aria-valuetext={minute + ' min'} type="range" min={0} max={max} value={minute}
          style={{ backgroundSize: (max ? minute * 100 / max : 0) + '% 4px, 100% 4px' }}
          disabled={disabled || !max} onChange={e => seek(Number(e.target.value))} />
        <div aria-hidden="true">{[0, 1, 2, 3, 4].map(n => <span key={n}>{Math.round(max * n / 4)}</span>)}</div>
      </div>
      <label><input key={minute} aria-label={t.shell.minute} inputMode="numeric" defaultValue={minute}
        disabled={disabled || !max} onFocus={e => { if (playing) toggle(); e.currentTarget.select() }} onBlur={e => {
          const raw = e.currentTarget.value.trim()
          if (raw && Number.isFinite(Number(raw))) seek(Number(raw))
          e.currentTarget.value = String(minute)
        }} onKeyDown={e => {
          if (e.key === 'Escape') e.currentTarget.value = String(minute)
          if (e.key === 'Enter' || e.key === 'Escape') e.currentTarget.blur()
        }} /> min</label>
    </div>
  </TimeSlot>
}
