import {differences} from './comparison'
import {defaults,type Studies,type Study,type Kind} from './studies'
import {unpack,maxBytes,type Restored,type RestoreMessage} from './reportBundle'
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
import { exampleProject } from './example'
import { readReport } from './report'
import { ProjectBar } from './ProjectBar'
import { MAX_BYTES, decodeProject, encodeProject, fieldLimit } from './share'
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
  // False until a hash read finishes or the user edits or opens a project, so the live hash sync
  // never overwrites a `#p=` link that is still being decoded.
  const [ready, setReady] = useState(false)
  const { lang } = useLang()
  const [state, setState] = useState<BuilderState>(() => ({
    ...initialState, report: readReport({}, Number(initialState.duration), lang),
  }))
  const [b,setB]=useState<BuilderState>()
  const [studies,setStudies]=useState<Studies>({})
  const [options,setOptions]=useState(defaults)
  const [restored,setRestored]=useState<Restored>()
  const [bundleMessage,notify]=useState('')
  // ZIP restore in progress: null when idle, 'starting' before the first progress message.
  const [restoring,setRestoring]=useState<'starting'|{done:number;total:number}|null>(null)
  const capture=useCallback((k:Kind,s:Study)=> {
    setStudies(prev=>({...prev,[k]:s}))
    if(k==='sweep'&&s.samples?.length!==s.config.values?.length){
      setOptions(prev=>prev.include.includes(k)?{...prev,include:prev.include.filter(x=>x!==k)}:prev)
    }
  },[])
  const [opened, setOpened] = useState(0)
  const report = state.report ?? readReport({}, Number(state.duration), lang)
  const setMinute = useCallback((minute: number) => {
    setState(current => current.report ? { ...current, report: { ...current.report, minute } } : current)
  }, [])
  const [meshOn, setMeshOn] = useState(false)
  const [last, setLast] = useState<Inspected | null>(null)
  const json = useMemo(() => solverProject(state), [state])
  // A visit without a project link lands on the worked example's view, not on the empty model.
  const [workspace, setWorkspace] = useState<Area>(() => location.hash.startsWith('#p=') ? 'model' : 'resistance')
  // True while the worked example is open and untouched.
  const [example, setExample] = useState(false)
  // True until the first link read, edit or opened project: only then may the example load.
  const firstVisit = useRef(true)
  const reporting = workspace === 'report'
  const resistance = workspace === 'resistance'
  const [tab, setTab] = useState<ModelTab>('section')
  const [selection, select] = useState('')
  const [barKey, setBarKey] = useState<string | null>(null)
  const thermalJson = thermalProject(state)
  const drawing = useRef<SVGSVGElement>(null)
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
  const restoreJob = useRef<{ worker: Worker; reject: (reason: Error) => void } | null>(null)
  // Bumps `seq` and kills a running restore. Terminate, not a message: the worker is busy in synchronous WASM.
  const stopRestore = useCallback(() => {
    const id = ++seq.current
    restoreJob.current?.worker.terminate()
    restoreJob.current?.reject(Error('Restore stopped'))
    restoreJob.current = null
    setRestoring(null)
    return id
  }, [])
  useEffect(() => () => { stopRestore() }, [stopRestore])
  // A rejected `#p=` link stays in the address bar until the user changes the builder.
  const [held, setHeld] = useState(false)
  const edit = (s: BuilderState) => {
    firstVisit.current = false
    setExample(false)
    stopRestore()
    notify('')
    setHeld(false)
    setReady(true)
    setState(s)
  }
  const apply = (r: OpenResult) => {
    if (r.ok) {
      const next = r.state
      firstVisit.current = false
      setExample(false)
      setReady(true)
      setState({ ...next, report: next.report ?? readReport({}, Number(next.duration), lang) })
      setOpened(n => n + 1)
      setTarget(undefined)
      setEnds(undefined)
      setB(undefined)
      setOptions(defaults)
      setStudies({})
      setRestored(undefined)
      notify('')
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

  const openExample = useEffectEvent(() => {
    if (!inspect || !firstVisit.current) return
    const result = openProject(exampleProject(), inspect, lang)
    apply(result)
    if (!result.ok) return
    setWorkspace('resistance')
    setExample(true)
  })

  // Link in the address bar: at load and whenever the user pastes another one.
  useEffect(() => {
    if (!inspect) return
    const read = async () => {
      const m = /^#p=(.*)$/.exec(location.hash)
      const mine = stopRestore()
      if (m) {
        firstVisit.current = false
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
      } else openExample()
      setReady(true)
    }
    void read()
    const onHash = () => void read()
    addEventListener('hashchange', onHash)
    return () => removeEventListener('hashchange', onHash)
  }, [inspect, stopRestore])

  // Live link: while the state is valid the hash follows it (replaceState: no history entries).
  // The untouched example keeps the address clean, so a reload shows it again.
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
  const request = available && (!hasFrp || longitudinal) && (resistance || reporting || typeof state.fire === 'object')
  const { result, computing, error, check, trace, aci, aciTrace, traceFailed, compare, checkError } = useSolver(
    insp?.ok ? thermalJson : null, request ? json : null, reporting ? report.minute : null,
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
    if (!ready || !valid || held || example) return
    let live = true
    const id = setTimeout(() => {
      encodeProject(fileJson).then((p) => live && history.replaceState(null, '', `#p=${p}`), () => {})
    }, 300)
    return () => {
      live = false
      clearTimeout(id)
    }
  }, [ready, valid, held, example, fileJson])

  useEffect(() => {
    if (!copied) return
    const id = setTimeout(() => setCopied(false), 2000)
    return () => clearTimeout(id)
  }, [copied])

  const onOpen = async (file: File) => {
    if (!inspect) return
    const id=stopRestore()
    if(file.name.toLowerCase().endsWith('.zip')){
      notify('')
      setMsg(null)
      setRestoring('starting')
      try{
        if(file.size>maxBytes)throw Error('ZIP > 256 MiB')
        const input=await unpack(new Uint8Array(await file.arrayBuffer()))
        if(seq.current!==id)return
        if(input.version!==__APP_VERSION__&&!confirm(input.version+' → '+__APP_VERSION__+(lang==='es'?' · ¿Recalcular?':' · Recalculate?'))){setRestoring(null);return}
        const data=await new Promise<Restored>((resolve,reject)=>{
          const worker=new Worker(new URL('./restore.worker.ts',import.meta.url),{type:'module'})
          restoreJob.current={worker,reject}
          const finish=()=>{worker.terminate();restoreJob.current=null}
          worker.onmessage=({data}:MessageEvent<RestoreMessage>)=>{
            if(restoreJob.current?.worker!==worker)return // Queued before a stop.
            if(data.kind==='progress')return setRestoring({done:data.done,total:data.total})
            finish()
            if(data.kind==='error')reject(Error(data.message));else resolve(data.restored)
          }
          worker.onerror=e=>{if(restoreJob.current?.worker!==worker)return;finish();reject(Error(e.message))}
          worker.postMessage(input)
        })
        if(seq.current!==id)return
        const a=openProject(data.a,inspect,lang)
        const other=data.b&&openProject(data.b,inspect,lang)
        if(!a.ok||(other&&!other.ok))throw Error('Invalid project')
        setRestoring(null)
        apply(a)
        if(other&&other.ok)setB(other.state)
        if(data.fields)setEnds({thermalJson:thermalProject(a.state),fields:data.fields})
        setOptions(data.options)
        setStudies(data.studies)
        setRestored(data)
        setWorkspace('report')
      }catch(e){if(seq.current===id){setRestoring(null);notify((lang==='es'?'ZIP rechazado · ':'ZIP rejected · ')+String(e))}}
      return
    }
    if (file.size > MAX_BYTES) return setMsg({ kind: 'fileTooBig' })
    let text: string
    try {
      text = await file.text()
    } catch {
      return setMsg({ kind: 'fileRead' })
    }
    if(seq.current===id)apply(openProject(text, inspect, lang))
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
  const fire = [fireName(state.fire), insp?.ok && state.duration + ' min'].filter(Boolean).join('  ·  ')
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
      project={compact => <ProjectBar disabled={!inspect} linkDisabled={!valid} saveDisabled={!isSavable(state) || (typeof state.fire === 'object' && !insp?.ok)}
        compact={compact} title={[identity?.project, identity?.element].filter(Boolean).join(' · ')} copied={copied}
        onOpen={f => void onOpen(f)} onSave={onSave} onCopy={() => void onCopy()} />}
      message={restoring ? <div className="app-alert app-restore">
        <span role="status">{lang==='es'?'Verificando ZIP':'Checking ZIP'}{restoring==='starting'&&(lang==='es'?' · calculando temperaturas…':' · calculating temperatures…')}</span>
        {restoring!=='starting'&&<>
          <span>{restoring.done.toLocaleString(lang)} / {restoring.total.toLocaleString(lang)} {lang==='es'?'muestras':'samples'}</span>
          <progress value={restoring.done} max={restoring.total} aria-label={lang==='es'?'Progreso de la verificación':'Verification progress'} />
        </>}
        <button className="lab-button" onClick={stopRestore}>{lang==='es'?'Cancelar':'Cancel'}</button>
      </div> : bundleMessage||message ? <div role="alert" className="app-alert">{bundleMessage||message}
        <button aria-label={p.dismiss} onClick={() => {notify('');setMsg(null)}}><Icon name="close" /></button>
      </div> : example && <div className="app-alert app-restore">
        <span role="status">{p.example}</span>
        <button className="lab-button" onClick={() => apply({ ok: true, state: initialState })}>{p.startBlank}</button>
        <button aria-label={p.dismiss} onClick={() => setExample(false)}><Icon name="close" /></button>
      </div>}>
      <div hidden={workspace !== 'model'} className="model-work" key={'model' + opened}>
        <SectionPanel cycle={{r:current, check:aci ?? check, minute, seek:setMinute}} drawing={drawing} openElement={openElement} draft={draft} bars={bars} selected={selected?.id} select={id => { select(id); setTab('reinforcement') }}
          state={state} setState={edit} insp={insp} wasmFailed={wasmFailed} last={last} meshOn={meshOn} setMeshOn={setMeshOn} />
        {tab !== 'fire' && <MechanicalEditor openElement={openElement} thermalReady={!!insp?.ok} draft={draft} saveDraft={onSave} state={state} selected={selected?.id} select={id => { select(id); setBarKey(null) }}
          tab={tab === 'section' ? 'reinforcement' : tab} setTab={setTab}
          errorPath={errorPath} update={mechanical => edit({ ...state, mechanical })}
          accepts={candidate => {
            if (!inspect || !insp?.ok) return false
            const next = { ...state, mechanical: { ...state.mechanical, reinforcement: candidate } }
            return readInspection(inspect(solverProject(next), false)).ok
          }} />}
      </div>
      {target && reinforcement && <ElementEditor drawing={drawing} key={target} layout={reinforcement} target={target}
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
      {inspect && <Comparison b={b} setB={setB} capture={capture} initialB={restored?.studies.models?.config.base==='B'} restored={restored?.studies.sweep} key={'compare' + opened} active={workspace === 'comparison'} state={state}
        inspect={inspect} compare={compare} ready={!!current && !computing} error={geometryError || problem || error}
        minute={minute} seek={setMinute} />}
      {resistance && hasFrp && <AciPanel r={current} key={opened + thermalJson} data={aci} unsupported={!longitudinal}
        minute={minute} duration={current?.minutes ?? 0} seek={setMinute} slab={state.template === 'slab'}
        maxBytes={fieldLimit(insp?.nodes ?? 0, Number(state.duration))}
        error={geometryError || problem || error || checkError} edit={() => openElement('links')}
        imported={!!ends} load={fields => setEnds(fields ? { thermalJson, fields } : undefined)} />}
      {reporting && (current
        ? <ReportPanel state={state} report={report} update={next => edit({ ...state, report: next })}
            seek={setMinute} r={current} bars={valid ? bars : []} check={check} trace={trace}
            aci={aci} aciTrace={aciTrace} traceFailed={traceFailed} checkError={checkError}
            session={{conflict:!!b&&!!differences(state,b,insp?.defaults??[]).length,state,b,studies,options,setOptions,capture,compare,fields:longitudinal?ends?.fields:undefined,restored}}
            incomplete={!filled} inspection={checked} />
        : <p className="app-status" role="status">{geometryError || (error ? t.errSolver : t.computing)}</p>)}
      <div hidden={!mapActive} className="map-work">
        <MapPanel aci={aci} active={mapActive} key={opened} r={current} minute={report.minute} setMinute={setMinute}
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
