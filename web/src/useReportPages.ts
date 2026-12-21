import { useEffect, useRef, useState } from 'react'
import { paginateReport } from './paginateReport'

/** Wait for lazy math, canvas paint and font metrics before enabling print. */
export function useReportPages(notice: string, pending: boolean) {
  const source = useRef<HTMLElement>(null)
  const sheets = useRef<HTMLDivElement>(null)
  const anchor = useRef<{ part: string; index: number; page: number; detail?: string } | null>(null)
  const [count, setCount] = useState(0)
  useEffect(() => {
    const article = source.current!,
      host = sheets.current!
    let revision = 0
    let frame = 0
    // Pagination replaces every sheet. Remember the section and its local
    // page so edits to earlier annexes don't take the reader back to page 1.
    const scroller = host.closest('.review')!
    const remember = () => {
      if (!article.inert) {
        anchor.current = null
        return
      }
      if (!host.children.length) return
      const top = scroller.getBoundingClientRect().top + 36
      let page = 0
      while (page + 1 < host.children.length && host.children[page + 1].getBoundingClientRect().top <= top) page++
      const part = host.children[page].getAttribute('data-part')!
      let start = page
      while (start && !host.children[start].querySelector('[data-detail]')
        && host.children[start - 1].getAttribute('data-part') === part) start--
      const detail = host.children[start].querySelector<HTMLElement>('[data-detail]')?.dataset.detail
      anchor.current = { part, index: page - start, page, detail }
    }
    const build = () => {
      if (!pending && article.clientWidth && !article.querySelector('[data-loading]')) {
        const total = paginateReport(article, host, notice)
        const position = anchor.current
        if (article.inert && position && total) {
          const section = Array.from(host.querySelectorAll('[data-part="' + position.part + '"]'))
          const start = position.detail ?
            Math.max(0, section.findIndex(sheet => sheet.querySelector('[data-detail="' + position.detail + '"]'))) : 0
          const next = section.findIndex((sheet, i) => i > start && sheet.querySelector('[data-detail]'))
          const end = next < 0 ? section.length : next
          const target = section[Math.min(start + position.index, end - 1)]
            ?? host.children[Math.min(position.page, total - 1)]
          target.scrollIntoView({ block: 'start' })
        }
        setCount(total)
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
    scroller.addEventListener('scroll', remember, { passive: true })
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
      scroller.removeEventListener('scroll', remember)
      window.removeEventListener('beforeprint', build)
      document.fonts.removeEventListener('loadingdone', refresh)
    }
  }, [notice, pending])
  return { source, sheets, count: pending ? 0 : count }
}
