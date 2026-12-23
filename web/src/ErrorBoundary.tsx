//! Last-resort screen for exceptions thrown while rendering.

import { Component, type ReactNode } from 'react'

// Self-contained on purpose: the boundary sits outside LangProvider, which can throw too.
const TEXT = {
  es: {
    title: 'Algo ha fallado al mostrar la página',
    body: 'La dirección de esta página guarda tu último proyecto válido. Cópiala antes de empezar de cero si quieres conservarlo.',
    retry: 'Reintentar',
    clean: 'Empezar de cero',
  },
  en: {
    title: 'Something went wrong while showing the page',
    body: "This page's address holds your last valid project. Copy it before starting over if you want to keep it.",
    retry: 'Try again',
    clean: 'Start over',
  },
}

/** Drops the project link, which may be what crashed the app, and reloads. */
function startClean() {
  history.replaceState(null, '', location.pathname + location.search)
  location.reload()
}

type State = { error: string | null }

/** Shows a fallback instead of a blank page. A class because React has no hook for error boundaries. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null }

  static getDerivedStateFromError(error: unknown): State {
    return { error: String(error) }
  }

  render() {
    const { error } = this.state
    if (error === null) return this.props.children
    const lang = navigator.language.startsWith('es') ? 'es' : 'en'
    const t = TEXT[lang]
    return (
      <div role="alert" lang={lang} className="mx-auto flex max-w-xl flex-col items-start gap-3 p-6">
        <h1 className="text-lg font-semibold">{t.title}</h1>
        <p>{t.body}</p>
        <pre className="w-full whitespace-pre-wrap break-words text-xs">{error}</pre>
        <div className="flex flex-wrap gap-2">
          <button type="button" className="lab-button lab-primary" onClick={() => this.setState({ error: null })}>{t.retry}</button>
          <button type="button" className="lab-button" onClick={startClean}>{t.clean}</button>
        </div>
      </div>
    )
  }
}
