import { useMemo, useState } from 'react'
import { LangProvider, useLang, useT } from './i18n'
import { MapPanel } from './MapPanel'
import { buildProject, failedInspection, initialState, readInspection, resetIfEdgeCountChanged, type BuilderState, type Inspected } from './builder'
import { SectionPanel } from './SectionPanel'
import { useSolver } from './useSolver'
import { useInspect } from './wasm'

function Header() {
  const t = useT()
  const { lang, setLang } = useLang()
  const btn = (l: 'es' | 'en') =>
    `min-h-11 min-w-11 cursor-pointer border-0 px-3.5 text-[13px] font-semibold ${lang === l ? 'bg-slate-900 text-white' : 'bg-white text-slate-700'}`
  return (
    <header className="flex flex-wrap items-center gap-4 border-b border-slate-200 bg-white px-8 py-4">
      <div className="flex items-center gap-2 text-lg">
        <img src={`${import.meta.env.BASE_URL}calcina-logo-light.svg`} alt="Calcina" className="block h-6 w-auto" />
        <span className="text-slate-600">·</span>
        <span className="font-medium">Fire Lab</span>
      </div>
      <a href={t.badgeHref} target="_blank" rel="noopener noreferrer" className="rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent border border-slate-300 bg-slate-100 px-2.5 py-[3px] text-xs font-medium text-slate-700 hover:bg-slate-200">{t.badge}</a>
      <div role="group" aria-label={t.langLabel} className="flex overflow-hidden rounded-lg border border-slate-300">
        <button type="button" aria-pressed={lang === 'es'} className={btn('es')} onClick={() => setLang('es')}>ES</button>
        <button type="button" aria-pressed={lang === 'en'} className={btn('en')} onClick={() => setLang('en')}>EN</button>
      </div>
    </header>
  )
}

function Lab() {
  const { fn: inspect, failed: wasmFailed } = useInspect()
  const [state, setState] = useState<BuilderState>(initialState)
  const [meshOn, setMeshOn] = useState(false)
  const [last, setLast] = useState<Inspected | null>(null)
  const json = useMemo(() => buildProject(state), [state])
  // One synchronous call (< 1 ms); the mesh is only requested while the overlay is on.
  // A throw must not unmount the tree: it becomes a generic failed inspection.
  const insp = useMemo(() => {
    if (!inspect) return null
    try {
      return readInspection(inspect(json, meshOn))
    } catch {
      return failedInspection()
    }
  }, [inspect, json, meshOn])
  // Adjust state while rendering: a new edge count invalidates the painted exposure.
  const reset = insp ? resetIfEdgeCountChanged(state, insp.outline.length / 2) : state
  if (reset !== state) setState(reset)
  if (insp && insp.outline.length > 0 && insp !== last) setLast(insp)

  const { result, computing, error } = useSolver(insp?.ok ? json : null)
  return (
    <main className="mx-auto box-border flex max-w-[1440px] flex-wrap gap-6 px-8 py-6">
      <SectionPanel state={state} setState={setState} insp={insp} wasmFailed={wasmFailed} last={last} meshOn={meshOn} setMeshOn={setMeshOn} />
      <MapPanel r={result} computing={computing} error={error} />
    </main>
  )
}

export default function App() {
  return (
    <LangProvider>
      <Header />
      <Lab />
      <footer className="px-8 pb-6 text-xs text-slate-500">Calcina v{__APP_VERSION__}</footer>
    </LangProvider>
  )
}
