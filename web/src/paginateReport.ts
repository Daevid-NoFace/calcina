/** Build static sheets from the rendered report. React retains ownership of the
 * continuous document. The preview and print media share these exact sheets. */
function snapshot(source: HTMLElement) {
  const copy = source.cloneNode(true) as HTMLElement
  copy.removeAttribute('id')
  const canvases = source.querySelectorAll('canvas')
  copy.querySelectorAll('canvas').forEach((canvas, i) => {
    canvas.getContext('2d')?.drawImage(canvases[i], 0, 0)
  })
  // SVG plots use measured pixel coordinates. Preserve their axes at paper width.
  const plots = source.querySelectorAll<SVGSVGElement>('svg.cursor-crosshair')
  copy.querySelectorAll<SVGSVGElement>('svg.cursor-crosshair').forEach((svg, i) => {
    svg.setAttribute('viewBox', `0 0 ${plots[i].clientWidth} ${plots[i].clientHeight}`)
    svg.classList.remove('cursor-crosshair')
  })
  copy.querySelectorAll<HTMLElement>('[id]').forEach((node) => {
    if (node.id.startsWith('detail-')) node.dataset.detail = node.id
    node.removeAttribute('id')
  })
  // The trace explorer is an interactive aid and duplicates the worked report.
  copy.querySelectorAll('.trace-details').forEach((node) => node.remove())
  copy.querySelectorAll('.sr-only').forEach((node) => node.remove())
  copy.querySelectorAll('th button').forEach((button) => button.replaceWith(button.textContent ?? ''))
  copy.querySelectorAll('.selected').forEach((row) => row.classList.remove('selected'))
  return copy
}

function div(name: string, text?: string) {
  const node = document.createElement('div')
  node.className = name
  if (text) node.textContent = text
  return node
}

/** Largest prefix that fits, measured with the final fonts and column widths. */
export function fittingPrefix(length: number, fits: (size: number) => boolean) {
  let low = 0,
    high = length
  while (low < high) {
    const mid = Math.ceil((low + high) / 2)
    if (fits(mid)) low = mid
    else high = mid - 1
  }
  return low
}

function fitWidth(block: HTMLElement) {
  for (const item of block.querySelectorAll<HTMLElement>('.scroll-table table,.math-line .katex-display')) {
    const width = item.parentElement!.clientWidth
    if (width && item.scrollWidth > width) item.style.zoom = String((width - 2) / item.scrollWidth)
  }
}

/** Keep the checks and warnings together. Only shorten the paper copy,
 * then print each shortened field in full on the following sheets. */
export function fitCover(nodes: Iterable<Pick<HTMLElement, 'textContent' | 'dataset'>>, fits: () => boolean) {
  if (fits()) return []
  const fields = Array.from(nodes, (node) => ({
    node,
    label: node.dataset.coverField!,
    text: node.textContent ?? '',
    chars: Array.from(node.textContent ?? ''),
  }))
  const preview = (limit: number) => {
    for (const { node, chars, text } of fields) {
      node.textContent = chars.length > limit ? chars.slice(0, limit).join('') + '…' : text
    }
    return fits()
  }
  // Avoid filling the cover with several thousand characters of metadata.
  const limit = fittingPrefix(96, preview)
  preview(limit)
  return fields.filter(({ chars }) => chars.length > limit).map(({ label, text }) => ({ label, text }))
}

export function paginateReport(source: HTMLElement, host: HTMLElement, notice: string) {
  const masthead = source.querySelector('.masthead')!
  const numbers: HTMLElement[] = []
  host.replaceChildren()
  for (const section of source.querySelectorAll('section')) {
    const id = section.id
    const copy = snapshot(section)
    copy.querySelector('.masthead')?.remove()
    const title = copy.querySelector('h2')?.textContent
    let caseTitle = ''
    function newPage() {
      const frame = div('sheet-frame')
      frame.dataset.part = id
      const sheet = document.createElement('article')
      sheet.className = 'a4-sheet'
      const header = masthead.cloneNode(true) as HTMLElement
      if (id.length === 1) header.firstElementChild!.textContent = `Calcina · ${id} · ${title}`
      if (caseTitle) header.firstElementChild!.textContent += ' · ' + caseTitle
      const body = div(id === 'F' ? 'sheet-body worked' : 'sheet-body')
      const footer = div('sheet-footer')
      const number = document.createElement('b')
      numbers.push(number)
      footer.append(`Calcina v${__APP_VERSION__} · ${notice}`, number)
      sheet.append(header, body, footer)
      frame.append(sheet)
      host.append(frame)
      return body
    }

    let body = newPage()
    const fits = () => body.scrollHeight <= body.clientHeight
    const place = (block: HTMLElement) => {
      body.append(block)
      fitWidth(block)
      if (fits()) return
      if (body.childElementCount > 1) {
        body = newPage()
        body.append(block)
        if (fits()) return
      }

      // Long reinforcement tables keep their caption and column headings.
      let tbody = block.querySelector('tbody')
      if (tbody) {
        const rows = Array.from(tbody.rows)
        tbody.replaceChildren()
        while (rows.length) {
          const current = tbody
          const count = fittingPrefix(rows.length, (n) => {
            current.replaceChildren(...rows.slice(0, n))
            return fits()
          })
          tbody.replaceChildren(...rows.splice(0, Math.max(1, count)))
          if (!rows.length) return
          const next = block.cloneNode(true) as HTMLElement
          next.querySelector('tbody')!.replaceChildren()
          body = newPage()
          body.append(next)
          tbody = next.querySelector('tbody')!
        }
      } else {
        // User notes may exceed a page. Split text only, never math or SVG.
        const text = block.querySelector<HTMLElement>(':scope > p:last-child,:scope > h1:last-child')
        if (!text || text.children.length) return
        const chars = Array.from(text.textContent ?? '')
        let paragraph = text
        while (chars.length) {
          const count = fittingPrefix(chars.length, (n) => {
            paragraph.textContent = chars.slice(0, n).join('')
            return fits()
          })
          paragraph.textContent = chars.splice(0, Math.max(1, count)).join('')
          if (!chars.length) return
          paragraph = text.cloneNode(false) as HTMLElement
          body = newPage()
          body.append(paragraph)
        }
      }
    }

    // Move headings with the content that follows them. Each mechanical case
    // starts on a fresh page, including each direction of a worked method.
    let pending = div('sheet-block')
    const flush = () => {
      if (!pending.childElementCount) return
      if (id === 'summary') {
        // Measure the whole cover before committing any page breaks.
        body.append(pending)
        fitWidth(pending)
      } else place(pending)
      pending = div('sheet-block')
    }
    function collect(parent: HTMLElement) {
      for (const node of Array.from(parent.children) as HTMLElement[]) {
        if (node.matches('.worked,.mechanics-case')) {
          if (node.matches('.mechanics-case')) {
            const another = !!caseTitle
            caseTitle = node.querySelector('h3')?.textContent ?? ''
            if (another) body = newPage()
            if (node.dataset.detail) pending.dataset.detail = node.dataset.detail
          }
          collect(node)
          flush()
        } else {
          const follow = node.nextElementSibling
          const introduction =
            node.matches('p') &&
            pending.querySelector('h3,h4') &&
            follow?.matches('[role="img"],.derivation,h4')
          pending.append(node)
          if (!node.matches('.folio,h2,h3,h4') && !introduction) flush()
        }
      }
    }
    collect(copy)
    flush()
    if (id === 'summary') {
      const continuation = fitCover(body.querySelectorAll<HTMLElement>('[data-cover-field]'), fits)
      if (!fits()) {
        // Even the checks alone can exceed one page for unusually many warnings.
        const blocks = Array.from(body.children) as HTMLElement[]
        body.replaceChildren()
        for (const block of blocks) place(block)
      }
      if (continuation.length) body = newPage()
      for (const { label, text } of continuation) {
        const block = div('sheet-block')
        const heading = document.createElement('h2')
        heading.textContent = label
        const value = document.createElement('p')
        value.textContent = text
        block.append(heading, value)
        place(block)
      }
    }
  }
  numbers.forEach((node, i) => (node.textContent = `${i + 1} / ${numbers.length}`))
  return numbers.length
}
