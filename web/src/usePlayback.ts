import { useEffect, useState } from 'react'

/** One shared minute. Manual seeks stop playback before switching samples. */
export function usePlayback(active: boolean, minute: number, max: number, setMinute: (m: number) => void) {
  const [playing, setPlaying] = useState(false)
  if (playing && (!active || minute >= max)) setPlaying(false)
  useEffect(() => {
    if (!active || !playing || minute >= max) return
    const id = setTimeout(() => setMinute(minute + 1), 50)
    return () => clearTimeout(id)
  }, [active, playing, minute, max, setMinute])
  useEffect(() => {
    if (!playing) return
    const pause = () => { if (document.hidden) setPlaying(false) }
    document.addEventListener('visibilitychange', pause)
    return () => document.removeEventListener('visibilitychange', pause)
  }, [playing])
  function seek(value: number) {
    setPlaying(false)
    setMinute(Math.max(0, Math.min(max, Math.round(value))))
  }
  function toggle() {
    if (!playing && minute >= max) setMinute(0)
    setPlaying(!playing)
  }
  return { minute, max, playing, toggle, seek }
}
