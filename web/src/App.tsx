import { ReportPanel } from './ReportPanel'
import { MechanicalEditor } from './MechanicalEditor'
import { complete, fieldLabel, placedBars, rowsOf, type MechanicalFields } from './reinforcement'
import { useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from 'react'
import { LangProvider, useLang, useT } from './i18n'
import { MapPanel } from './MapPanel'
import { buildProject, solverProject, failedInspection, fmt, initialState, openProject, isSavable, prettyProject, readInspection, resetIfEdgeCountChanged, thermalProject, translateError, type BuilderState, type Inspected, type OpenResult } from './builder'
import { dropOutside, followBars } from './pins'
import { readReport } from './report'
import { ProjectBar } from './ProjectBar'
import { MAX_BYTES, decodeProject, encodeProject } from './share'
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

/** Last failed open / link action, kept untranslated so a language switch retranslates it. */
type Msg = { kind: 'open'; code: string; params: Record<string, unknown> } | { kind: 'fileTooBig' | 'fileRead' | 'linkBad' | 'copyFailed' | 'linkInvalid' }

function Lab() {
  const t = useT()
  const { fn: inspect, failed: wasmFailed } = useInspect()
  const [msg, setMsg] = useState<Msg | null>(null)
  const [copied, setCopied] = useState(false)
  // False until the first `#p=` link has been read, so the live hash sync never overwrites it.
  const [ready, setReady] = useState(false)
  const { lang } = useLang()
  const [state, setState] = useState<BuilderState>(() => ({
    ...initialState, report: readReport({}, Number(initialState.duration), lang),
  }))
  const [opened, setOpened] = useState(0)
  const report = state.report ?? readReport({}, Number(state.duration), lang)
  const setMinute = useCallback((minute: number) => {
    setState(current => current.report ? { ...current, report: { ...current.report, minute } } : current)
  }, [])
  const [meshOn, setMeshOn] = useState(false)
  const [last, setLast] = useState<Inspected | null>(null)
  const json = useMemo(() => solverProject(state), [state])
  const [workspace, setWorkspace] = useState<'model' | 'thermal' | 'resistance' | 'report'>('model')
  const reporting = workspace === 'report'
  const resistance = workspace === 'resistance'
  const [tab, setTab] = useState<keyof MechanicalFields>('reinforcement')
  const [selection, select] = useState('')
  const thermalJson = thermalProject(state)
  // Inspect geometry separately so reinforcement errors never invalidate the thermal mesh.
  // A throw must not unmount the tree: it becomes a generic failed inspection.
  const insp = useMemo(() => {
    if (!inspect) return null
    try {
      return readInspection(inspect(thermalJson, meshOn))
    } catch {
      return failedInspection()
    }
  }, [inspect, thermalJson, meshOn])
  // Adjust state while rendering: a new edge count invalidates the painted exposure.
  const reset = insp ? resetIfEdgeCountChanged(state, insp.outline.length / 2) : state
  if (reset !== state) setState(reset)
  if (insp && insp.outline.length > 0 && insp !== last) setLast(insp)

  // Latest hash read wins; any user edit or file open bumps it and so cancels a read in flight.
  const seq = useRef(0)
  // A rejected `#p=` link stays in the address bar until the user changes the builder.
  const [held, setHeld] = useState(false)
  const edit = (s: BuilderState) => {
    seq.current++
    setHeld(false)
    setState(s)
  }
  const apply = (r: OpenResult) => {
    if (r.ok) {
      const next = r.state
      setState({ ...next, report: next.report ?? readReport({}, Number(next.duration), lang) })
      setOpened(n => n + 1)
      setTab('reinforcement')
      setWorkspace('model')
      setMsg(null)
      setHeld(false)
    } else setMsg({ kind: 'open', code: r.code, params: r.params })
  }

  const openLink = useEffectEvent((text: string) => {
    if (!inspect) return
    const result = openProject(text, inspect, lang)
    if (result.ok && result.state.report) result.state.report.identity = undefined
    apply(result)
    if (!result.ok) setHeld(true)
  })

  // Link in the address bar: at load and whenever the user pastes another one.
  useEffect(() => {
    if (!inspect) return
    const read = async (initial: boolean) => {
      const m = /^#p=(.*)$/.exec(location.hash)
      const mine = ++seq.current
      if (m) {
        let text: string | null = null
        try {
          text = await decodeProject(m[1])
        } catch {
          // Bad link.
        }
        if (mine !== seq.current) return
        if (text !== null) openLink(text)
        else {
          setMsg({ kind: 'linkBad' })
          setHeld(true)
        }
      }
      if (initial) setReady(true)
    }
    void read(true)
    const onHash = () => void read(false)
    addEventListener('hashchange', onHash)
    return () => removeEventListener('hashchange', onHash)
  }, [inspect])

  // Live link: while the state is valid the hash follows it (replaceState: no history entries).
  const filled = complete(state.mechanical)
  const checked = useMemo(() => {
    if (!inspect || !insp?.ok || json === thermalJson) return insp
    if (!filled) return null
    try {
      return readInspection(inspect(json, false))
    } catch {
      return failedInspection()
    }
  }, [inspect, insp, json, thermalJson, filled])
  const valid = !!checked?.ok
  const reinforcement = state.mechanical?.reinforcement
  const bars = useMemo(() => placedBars(reinforcement, checked?.barPositions), [reinforcement, checked])
  const rows = rowsOf(reinforcement)
  const selected = rows.find(row => row.id === selection) ?? rows[0]
  const errorPath = String(checked?.params.path ?? '')
  const problem = !filled ? t.editor.incomplete : insp?.ok && checked && !checked.ok
    ? translateError(checked.code, { ...checked.params, path: fieldLabel(errorPath, t.editor, state.template === 'slab') }, t, state.template).message
    : null
  const available = valid && bars.length > 0
  const { result, computing, error, check, trace } = useSolver(insp?.ok ? thermalJson : null, (resistance || reporting) && available ? json : null, reporting ? report.minute : null)
  const current = result?.input === thermalJson && insp?.ok ? result : null
  const tracked = useMemo(() => {
    if (!valid) return report.pins
    const next = followBars(report.pins, bars)
    return current ? dropOutside(next, current) : next
  }, [report.pins, bars, current, valid])
  // Reconcile loaded references and edited rows before either save path can run.
  const minute = insp?.ok ? Math.min(report.minute, Number(state.duration)) : report.minute
  if (minute !== report.minute || tracked.length !== report.pins.length || tracked.some((pin, i) => pin !== report.pins[i])) {
    setState({ ...reset, report: { ...report, minute, pins: tracked } })
  }
  const fileJson = buildProject(state)
  useEffect(() => {
    if (!ready || !valid || held) return
    let live = true
    const id = setTimeout(() => {
      encodeProject(fileJson).then((p) => live && history.replaceState(null, '', `#p=${p}`), () => {})
    }, 300)
    return () => {
      live = false
      clearTimeout(id)
    }
  }, [ready, valid, held, fileJson])

  useEffect(() => {
    if (!copied) return
    const id = setTimeout(() => setCopied(false), 2000)
    return () => clearTimeout(id)
  }, [copied])

  const onOpen = async (file: File) => {
    if (!inspect) return
    seq.current++
    if (file.size > MAX_BYTES) return setMsg({ kind: 'fileTooBig' })
    let text: string
    try {
      text = await file.text()
    } catch {
      return setMsg({ kind: 'fileRead' })
    }
    apply(openProject(text, inspect, lang))
  }
  const onSave = () => {
    const a = document.createElement('a')
    const file = new Blob([prettyProject(state)], { type: 'application/json' })
    if (file.size > MAX_BYTES) return setMsg({ kind: 'fileTooBig' })
    const url = URL.createObjectURL(file)
    a.href = url
    a.download = `calcina-${state.template}.json`
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  const onCopy = async () => {
    if (!valid) return setMsg({ kind: 'linkInvalid' })
    try {
      history.replaceState(null, '', `#p=${await encodeProject(fileJson)}`)
      await navigator.clipboard.writeText(location.href)
      setMsg(null)
      setHeld(false)
      setCopied(true)
    } catch {
      setMsg({ kind: 'copyFailed' })
    }
  }
  const p = t.builder.project
  const message = !msg ? null
    : msg.kind === 'open' ? fmt(p.openFailed, { message: translateError(msg.code, msg.params, t, state.template).message })
    : p[msg.kind]

  return (
    <main className="mx-auto box-border max-w-[1440px] px-3 py-5 sm:px-8">
      <nav className="mb-5 flex flex-wrap gap-2">
        {(['model', 'thermal', 'resistance', 'report'] as const).map(key =>
          <button key={key} className="lab-button" aria-pressed={workspace === key} onClick={() => setWorkspace(key)}>{t.editor[key]}</button>)}
      </nav>
      {problem && <div role="alert" className="mb-4 rounded-lg border border-red-200 bg-red-50 p-3 text-danger">
        <strong>{problem}</strong> {t.editor.draft}
      </div>}
      <div className={workspace !== 'model' ? 'hidden' : 'grid items-start gap-5 lg:grid-cols-[420px_minmax(0,1fr)]'}>
      <SectionPanel bars={bars} selected={selected?.id} select={id => { select(id); setTab('reinforcement') }} state={state} setState={edit} insp={insp} wasmFailed={wasmFailed} last={last} meshOn={meshOn} setMeshOn={setMeshOn}
        projectBar={<ProjectBar disabled={!inspect} linkDisabled={!valid} saveDisabled={!isSavable(state)} copied={copied} onOpen={(f) => void onOpen(f)} onSave={onSave} onCopy={() => void onCopy()} />}
        message={message} onDismiss={() => setMsg(null)} />
      <MechanicalEditor state={state} selected={selected?.id} select={select} tab={tab} setTab={setTab}
        errorPath={errorPath} update={mechanical => edit({ ...state, mechanical })}
        accepts={candidate => {
          if (!inspect || !insp?.ok) return false
          const next = { ...state, mechanical: { ...state.mechanical, reinforcement: candidate } }
          return readInspection(inspect(solverProject(next), false)).ok
        }} />
      </div>
      {resistance && !available && <div role="status" className="rounded-xl border border-slate-200 bg-white p-6">
        <p className="mb-4">{!valid ? t.results.invalid : t.results.noBars}</p>
        <button className="lab-button lab-primary" onClick={() => setWorkspace('model')}>{t.editor.model}</button>
      </div>}
      {reporting && (current
        ? <ReportPanel state={state} report={report} update={next => edit({ ...state, report: next })}
            seek={setMinute} r={current} bars={valid ? bars : []} check={check} trace={trace}
            incomplete={!filled} inspection={checked} />
        : <p role="status">{wasmFailed || error ? t.errSolver : insp && !insp.ok
          ? translateError(insp.code, insp.params, t, state.template).message : t.computing}</p>)}
      <div hidden={reporting || workspace === 'model' || (resistance && !available)}>
        <MapPanel active={workspace === 'thermal' || resistance} key={opened} r={current} minute={report.minute} setMinute={setMinute}
          tracked={tracked} setPins={pins => edit({ ...state, report: { ...report, pins } })} computing={computing} error={error}
          resistance={resistance && available} check={check} bars={valid ? bars : null} />
      </div>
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
