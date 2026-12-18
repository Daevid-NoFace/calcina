import { useEffect, useRef, useState } from 'react'
import { paginateReport } from './paginateReport'

/** Wait for lazy math, canvas paint and font metrics before enabling print. */
export function useReportPages(notice: string, pending: boolean) {
  const source = useRef<HTMLElement>(null)
  const sheets = useRef<HTMLDivElement>(null)
  const [count, setCount] = useState(0)
  useEffect(() => {
    const article = source.current!,
      host = sheets.current!
    let revision = 0
    let frame = 0
    const build = () => {
      if (!pending && article.clientWidth && !article.querySelector('[data-loading]')) {
        setCount(paginateReport(article, host, notice))
      }
    }
    const refresh = () => {
      const current = ++revision
      cancelAnimationFrame(frame)
      const loading = pending || !!article.querySelector('[data-loading]')
      if (loading) {
        host.replaceChildren()
        setCount(0)
        return
      }
      frame = requestAnimationFrame(async () => {
        await document.fonts.ready
        if (current !== revision) return
        frame = requestAnimationFrame(build)
      })
    }
    const resize = new ResizeObserver(([entry]) => {
      const sheet = host.querySelector<HTMLElement>('.a4-sheet')
      const width = sheet?.offsetWidth ?? (210 * 96) / 25.4
      host.style.setProperty(
        '--paper-scale',
        String(Math.min(1, entry.target.getBoundingClientRect().width / width)),
      )
      refresh()
    })
    resize.observe(article)
    const changes = new MutationObserver(refresh)
    changes.observe(article, { childList: true, subtree: true, characterData: true, attributes: true })
    window.addEventListener('beforeprint', build)
    document.fonts.addEventListener('loadingdone', refresh)
    refresh()
    return () => {
      revision++
      cancelAnimationFrame(frame)
      resize.disconnect()
      changes.disconnect()
      window.removeEventListener('beforeprint', build)
      document.fonts.removeEventListener('loadingdone', refresh)
    }
  }, [notice, pending])
  return { source, sheets, count: pending ? 0 : count }
}
