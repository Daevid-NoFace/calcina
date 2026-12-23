import { renderToStaticMarkup } from 'react-dom/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ErrorBoundary } from './ErrorBoundary'

/** The server renderer rethrows instead of using boundaries, so render the failed state by hand. */
function fallback(language: string) {
  vi.stubGlobal('navigator', { language })
  const boundary = new ErrorBoundary({ children: null })
  boundary.state = ErrorBoundary.getDerivedStateFromError(new Error('<bad> & worse'))
  return renderToStaticMarkup(boundary.render())
}

afterEach(() => vi.unstubAllGlobals())

describe('ErrorBoundary', () => {
  it('keeps the thrown message in state', () => {
    expect(ErrorBoundary.getDerivedStateFromError(new Error('boom'))).toEqual({ error: 'Error: boom' })
    expect(ErrorBoundary.getDerivedStateFromError(undefined)).toEqual({ error: 'undefined' })
  })

  it('renders its children when nothing failed', () => {
    expect(renderToStaticMarkup(<ErrorBoundary><p>app</p></ErrorBoundary>)).toBe('<p>app</p>')
  })

  it.each([
    ['es-ES', 'es', 'Algo ha fallado al mostrar la página', 'Reintentar', 'Empezar de cero'],
    ['en-GB', 'en', 'Something went wrong while showing the page', 'Try again', 'Start over'],
  ])('shows the fallback for %s', (language, lang, title, retry, clean) => {
    const html = fallback(language)
    expect(html).toContain('role="alert"')
    expect(html).toContain(`lang="${lang}"`)
    expect(html).toContain(title)
    expect(html).toContain('Error: &lt;bad&gt; &amp; worse')
    expect(html).toContain(`>${retry}</button>`)
    expect(html).toContain(`>${clean}</button>`)
  })
})
