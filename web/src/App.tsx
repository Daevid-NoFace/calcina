import { Comparison } from './ComparisonWorkspace'
import { AciPanel } from './AciPanel'
import { ElementEditor } from './ElementEditor'
import { fireName } from './projectV3'
import { ReportPanel } from './ReportPanel'
import { MechanicalEditor } from './MechanicalEditor'
import { complete, fieldLabel, placedBars, rowsOf } from './reinforcement'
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
import { useModelDraft } from './modelDraft'
import { Shell, type Area, type ModelTab } from './Workspace'
import { Icon } from './Icon'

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
  const [workspace, setWorkspace] = useState<Area>('model')
  const reporting = workspace === 'report'
  const resistance = workspace === 'resistance'
  const [tab, setTab] = useState<ModelTab>('section')
  const [selection, select] = useState('')
  const [barKey, setBarKey] = useState<string | null>(null)
  const thermalJson = thermalProject(state)
  const [target, setTarget] = useState<string>()
  const [ends, setEnds] = useState<{ thermalJson: string; fields: string }>()
  if (ends && ends.thermalJson !== thermalJson) setEnds(undefined)
  function openElement(id: string) {
    setWorkspace('model')
    setTab('reinforcement')
    if (id !== 'links') select(id)
    setTarget(id)
  }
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
      setTarget(undefined)
      setEnds(undefined)
      setTab(rowsOf(next.mechanical?.reinforcement).length ? 'reinforcement' : 'section')
      select('')
      setBarKey(null)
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
  const draft = useModelDraft(state, bars)
  const rows = rowsOf(reinforcement)
  const selected = rows.find(row => row.id === selection) ?? rows[0]
  const errorPath = String(checked?.params.path ?? '')
  const problem = !filled ? t.editor.incomplete : insp?.ok && checked && !checked.ok
    ? translateError(checked.code, { ...checked.params, path: fieldLabel(errorPath, t.editor, state.template === 'slab') }, t, state.template).message
    : null
  const available = valid && bars.length > 0
  const longitudinal = rows.some(x => x.row.material?.type === 'gfrp')
  const hasFrp = longitudinal || reinforcement?.stirrups?.material?.type === 'gfrp'
  const mapActive = workspace === 'thermal' || (resistance && !hasFrp)
  const request = available && (hasFrp ? resistance && longitudinal : resistance || reporting)
  const { result, computing, error, check, trace, aci, compare, checkError } = useSolver(
    insp?.ok ? thermalJson : null, request ? json : null, reporting && !hasFrp ? report.minute : null,
    longitudinal ? ends?.fields : undefined)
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

  const rowBars = bars.filter(bar => bar.row === selected?.id)
  const selectedBar = barKey === '' ? undefined : rowBars.find(bar => bar.key === barKey) ?? rowBars[Math.floor((rowBars.length - 1) / 2)]
  const exposed = (state.exposure ?? insp?.defaults)?.filter(x => x === 'fire').length
  const side = exposed === 1 ? t.shell.face : t.shell.faces
  const label = exposed === 1 ? t.shell.exposedOne : t.shell.exposed
  const fire = [fireName[state.fire], insp?.ok && state.duration + ' min'].filter(Boolean).join('  ·  ')
  const exposure = lang === 'es' ? side + ' ' + label : label + ' ' + side
  const subtitle = <>{fire}{exposed != null && <span className="app-exposure">{'  ·  ' + exposed + ' '}
    <span>{exposure}</span><span>{side}</span>
  </span>}</>
  const identity = report.identity
  const geometryError = wasmFailed ? t.builder.loadError : insp && !insp.ok
    ? translateError(insp.code, insp.params, t, state.template).message : null
  return (
    <Shell area={workspace} navigate={setWorkspace} element={identity?.element || identity?.project} subtitle={subtitle}
      problem={problem} modelTab={tab} setModelTab={setTab} selectedBar={selectedBar}
      selectBar={bar => { if (bar) select(bar.row); setBarKey(bar?.key ?? '') }}
      project={compact => <ProjectBar disabled={!inspect} linkDisabled={!valid} saveDisabled={!isSavable(state)}
        compact={compact} title={[identity?.project, identity?.element].filter(Boolean).join(' · ')} copied={copied}
        onOpen={f => void onOpen(f)} onSave={onSave} onCopy={() => void onCopy()} />}
      message={message && <div role="alert" className="app-alert">{message}
        <button aria-label={p.dismiss} onClick={() => setMsg(null)}><Icon name="close" /></button>
      </div>}>
      <div hidden={workspace !== 'model'} className="model-work" key={'model' + opened}>
        <SectionPanel openElement={openElement} draft={draft} bars={bars} selected={selected?.id} select={id => { select(id); setTab('reinforcement') }}
          state={state} setState={edit} insp={insp} wasmFailed={wasmFailed} last={last} meshOn={meshOn} setMeshOn={setMeshOn} />
        <MechanicalEditor openElement={openElement} thermalReady={!!insp?.ok} draft={draft} saveDraft={onSave} state={state} selected={selected?.id} select={id => { select(id); setBarKey(null) }}
          tab={tab === 'section' ? 'reinforcement' : tab} setTab={setTab}
          errorPath={errorPath} update={mechanical => edit({ ...state, mechanical })}
          accepts={candidate => {
            if (!inspect || !insp?.ok) return false
            const next = { ...state, mechanical: { ...state.mechanical, reinforcement: candidate } }
            return readInspection(inspect(solverProject(next), false)).ok
          }} />
      </div>
      {target && reinforcement && <ElementEditor key={target} layout={reinforcement} target={target}
        change={openElement} close={() => setTarget(undefined)}
        save={next => edit({ ...state, mechanical: { ...state.mechanical, reinforcement: next } })}
        validate={candidate => {
          if (!inspect || !insp?.ok) return t.editor.incomplete
          const next = { ...state, mechanical: { ...state.mechanical, reinforcement: candidate } }
          const validation = readInspection(inspect(solverProject(next), false))
          if (validation.ok) return null
          const path = fieldLabel(String(validation.params.path ?? ''), t.editor, state.template === 'slab')
          return translateError(validation.code, { ...validation.params, path }, t, state.template).message
        }} />}
      {inspect && <Comparison key={'compare' + opened} active={workspace === 'comparison'} state={state}
        inspect={inspect} compare={compare} ready={!!current && !computing} error={geometryError || problem || error}
        minute={minute} seek={setMinute} />}
      {resistance && hasFrp && <AciPanel key={opened + thermalJson} data={aci} unsupported={!longitudinal}
        minute={minute} duration={current?.minutes ?? 0} seek={setMinute} slab={state.template === 'slab'}
        error={geometryError || problem || error || checkError} edit={() => openElement('links')}
        imported={!!ends} load={fields => setEnds(fields ? { thermalJson, fields } : undefined)} />}
      {reporting && (current
        ? <ReportPanel state={state} report={report} update={next => edit({ ...state, report: next })}
            seek={setMinute} r={current} bars={valid && !hasFrp ? bars : []} check={check} trace={trace}
            incomplete={!filled} inspection={checked} />
        : <p className="app-status" role="status">{geometryError || (error ? t.errSolver : t.computing)}</p>)}
      <div hidden={!mapActive} className="map-work">
        <MapPanel active={mapActive} key={opened} r={current} minute={report.minute} setMinute={setMinute}
          tracked={tracked} setPins={pins => edit({ ...state, report: { ...report, pins } })} computing={computing}
          pendingOutline={insp?.ok ? insp.outline : undefined} pendingSlab={state.template === 'slab'}
          duration={insp?.ok ? Number(state.duration) : undefined}
          error={geometryError || error} resistance={resistance} check={check} bars={valid ? bars : null} />
      </div>
    </Shell>
  )
}

export default function App() {
  return <LangProvider><Lab /></LangProvider>
}
