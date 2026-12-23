import {studyKey,type Kind,type Study,type StudyConfig} from './studies'
import { useEffect, useMemo, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import {
  openProject,
  prettyProject,
  readInspection,
  solverProject,
  translateError,
  type BuilderState,
  type RawInspection,
} from './builder'
import { fireName } from './projectV3'
import { complete, placedBars, rowsOf } from './reinforcement'
import { Segmented, SidebarSlot, ToolbarSlot } from './Workspace'
import { Timeline, usePlayback } from './Timeline'
import { ModelFactors } from './ModelFactors'
import { modeLabel, differences, download, timeLabel, type Compare, type Pair, type Variant } from './comparison'
import { PairResults } from './PairResults'
import { VariantEditor } from './VariantEditor'
import { Sweep } from './Sweep'
import { MAX_BYTES } from './share'
import './comparison.css'

type Props = {
  b?:BuilderState
  setB:(b:BuilderState)=>void
  capture:(kind:Kind,study:Study)=>void
  initialB:boolean
  restored?:Study
  state: BuilderState
  active: boolean
  ready: boolean
  error?: string | null
  inspect: (json: string, mesh: boolean) => RawInspection
  compare: Compare
  minute: number
  seek: (m: number) => void
}
type Mode = 'variants' | 'models' | 'sweep'

function Detail({
  state,
  inspect,
  label,
  result,
  original,
}: {
  state: BuilderState
  inspect: Props['inspect']
  label: string
  result?: Variant
  original?: BuilderState
}) {
  const es = useLang().lang === 'es'
  const t = useT().editor
  const json = solverProject(state)
  const prior = original && solverProject(original)
  const geometry = useMemo(() => {
    const info = readInspection(inspect(json, false))
    const outline = Array.from(info.outline, (v) => v * 1000)
    const points = Array.from({ length: outline.length / 2 }, (_, i) => [outline[i * 2], outline[i * 2 + 1]])
    const w = Math.max(...points.map((p) => p[0])),
      h = Math.max(...points.map((p) => p[1]))
    const bars = placedBars(state.mechanical?.reinforcement, info.barPositions)
    const ghost =
      prior && original
        ? placedBars(original.mechanical?.reinforcement, readInspection(inspect(prior, false)).barPositions)
        : []
    return { points, w, h, bars, ghost, exposure: state.exposure ?? info.defaults }
  }, [json, prior, inspect, state.mechanical, state.exposure, original])
  const { points, w, h, bars, ghost } = geometry
  const layout = state.mechanical?.reinforcement
  const rows = rowsOf(layout)
  const [picked, pick] = useState(0)
  const row = rows[picked] ?? rows[0]
  const links = layout?.stirrups
  const action = state.mechanical?.actions
  const mode = result?.times.governing
  const color = label === 'A' || label === 'Bisby' ? '#0669ce' : '#00796b'
  const height = Math.min(h, w * 0.52)
  const centre = row?.face === 'top' ? h - row.row.a_mm : (row?.row.a_mm ?? 0)
  const offset = Math.max(0, Math.min(h - height, centre - height / 2))
  return (
    <section className="compare-detail">
      <div>
        <h3 style={{ color }}>
          {label}
          {result && ' · ' + result.method.toUpperCase()}
        </h3>
        {rows.length > 1 && (
          <select
            className="lab-field"
            aria-label={label + ' · ' + t.row}
            value={rows.indexOf(row)}
            onChange={(e) => pick(Number(e.target.value))}
          >
            {rows.map((entry, i) => (
              <option key={i} value={i}>
                {t[entry.face]} {entry.i + 1}
              </option>
            ))}
          </select>
        )}
        {row && (
          <p>
            {' '}
            {row.row.n} Ø{row.row.diameter_mm} {row.row.material?.type === 'gfrp' ? 'GFRP' : es ? 'Acero' : 'Steel'}
            <br />a = {row.row.a_mm} mm
          </p>
        )}
        <p>
          M {action?.m_ed_fi_knm ?? '—'} kN·m{state.template === 'slab' ? '/m' : ''} · V {action?.v_ed_fi_kn ?? '—'} kN
          {state.template === 'slab' ? '/m' : ''}
        </p>
        {result && (
          <>
            <p>
              {es ? 'Primer fallo' : 'First failure'} · {modeLabel(mode, es)}
            </p>
            <strong>{timeLabel(result.times.first, es)}</strong>
          </>
        )}
      </div>
      {w > 0 && height > 0 && (
        <svg viewBox={[-5, offset - 6, w + 10, height + 12].join(' ')} aria-label={label} role="img">
          <g transform={'translate(0 ' + (2 * offset + height) + ') scale(1 -1)'}>
            <polygon
              points={points.map((p) => p.join(',')).join(' ')}
              fill="#e4ecf7"
              stroke="#859ab7"
              strokeWidth={2}
            />
            {points.map(([x, y], i) => {
              const [x2, y2] = points[(i + 1) % points.length]
              return geometry.exposure[i] === 'fire' ? (
                <line key={i} x1={x} y1={y} x2={x2} y2={y2} stroke="#db6018" strokeWidth={2} />
              ) : null
            })}
            {links && state.template === 'rect' && (
              <rect
                x={links.cover_mm}
                y={links.cover_mm}
                width={Math.max(0, w - 2 * links.cover_mm)}
                height={Math.max(0, h - 2 * links.cover_mm)}
                fill="none"
                stroke="#19766c"
                rx={8}
                strokeWidth={links.diameter_mm / 2}
              />
            )}
            {ghost.map((b) => (
              <circle
                key={b.key}
                cx={state.template === 'slab' ? (b.x * w) / 1000 : b.x}
                cy={b.y}
                r={b.diameter / 2}
                fill="none"
                stroke="#54637b"
                strokeDasharray="3 2"
                strokeWidth="2"
              />
            ))}
            {bars.map((b) => (
              <circle
                key={b.key}
                cx={state.template === 'slab' ? (b.x * w) / 1000 : b.x}
                cy={b.y}
                r={b.diameter / 2}
                stroke="white"
                fill={color}
                strokeWidth="2"
              />
            ))}
          </g>
        </svg>
      )}
    </section>
  )
}

export function Comparison({ initialB,b,setB,capture,restored,state, active, ready, error, inspect, compare, minute, seek }: Props) {
  const es = useLang().lang === 'es'
  const t = useT()
  const [mode, setMode] = useState<Mode>('variants')

  const [draft, setDraft] = useState<BuilderState>()
  const [useB, setUseB] = useState(restored?restored.config.base==='B':initialB)
  const [warning, warn] = useState('')
  const [response, setResponse] = useState<{ key: string; pair?: Pair; error?: string }>()
  const input = useRef<HTMLInputElement>(null)
  const variants = mode === 'variants',
    models = mode === 'models'
  const playback = usePlayback(active && mode !== 'sweep', minute, Number(state.duration), seek)
  const aJson = solverProject(state)
  const defaults = useMemo(
    () => (active ? readInspection(inspect(aJson, false)).defaults : []),
    [inspect, aJson, active],
  )
  const labels = es
    ? { section: 'Sección', exposure: 'Exposición', fire: 'Incendio', duration: 'Duración' }
    : { section: 'Section', exposure: 'Exposure', fire: 'Fire', duration: 'Duration' }
  const mismatch = (next: BuilderState) =>
    differences(state, next, defaults)
      .map((k) => labels[k])
      .join(', ')
  const conflict = b && mismatch(b)
  const base = !variants && useB && b ? b : state
  const json = solverProject(base)
  const bJson = b && solverProject(b)
  const hasRows = rowsOf(base.mechanical?.reinforcement).length > 0
  const hasFrp = rowsOf(base.mechanical?.reinforcement).some((x) => x.row.material?.type === 'gfrp')
  const blocked = !!error || !ready || !hasRows || !!(conflict && (variants || useB))
  const request =
    variants && bJson
      ? JSON.stringify({ kind: 'variants', project: JSON.parse(bJson) })
      : models && hasFrp
        ? '{"kind":"models"}'
        : ''
  const key = json + '\n' + request
  const result = !blocked && response?.key === key ? response : undefined
  const pair = result?.pair
  useEffect(()=>{
    if(!active||!pair||mode==='sweep')return
    const config:StudyConfig={base:models&&useB?'B':'A'}
    capture(mode,{config,key:studyKey(mode,config,aJson,bJson),pair})
  },[active,pair,mode,models,useB,aJson,bJson,capture])
  useEffect(() => {
    if (!active || blocked || !request || result) return
    let stale = false
    compare(json, request)
      .then((text) => {
        if (!stale) setResponse({ key, pair: JSON.parse(text) })
      })
      .catch((e) => {
        if (!stale) setResponse({ key, error: String(e) })
      })
    return () => {
      stale = true
    }
  }, [active, blocked, request, json, key, compare, result])
  function validate(next: BuilderState) {
    if (!complete(next.mechanical) || !rowsOf(next.mechanical?.reinforcement).length) return t.editor.incomplete
    const info = readInspection(inspect(solverProject(next), false))
    return info.ok ? null : translateError(info.code, info.params, t, next.template).message
  }
  function replace(next: BuilderState) {
    const diff = mismatch(next)
    if (diff) return warn((es ? 'B incompatible · ' : 'Incompatible B · ') + diff)
    const invalid = validate(next)
    if (invalid) return warn(invalid)
    if (b && !window.confirm(es ? '¿Reemplazar la variante B?' : 'Replace variant B?')) return
    setB(next)
    setDraft(undefined)
    setMode('variants')
    warn('')
  }
  async function load(file: File) {
    if (file.size > MAX_BYTES) return warn(t.builder.project.fileTooBig)
    const node = input.current
    try {
      const opened = openProject(await file.text(), inspect)
      if (node !== input.current) return
      if (opened.ok) replace(opened.state)
      else warn(translateError(opened.code, opened.params, t, state.template).message)
    } catch {
      warn(es ? 'No se pudo leer B' : 'Could not read B')
    }
  }
  const editing = !!draft
  return (
    <>
      {active && (
        <div className="comparison">
          <ToolbarSlot>
            <Segmented<Mode>
              label={t.editor.comparison}
              value={mode}
              onChange={(next) => {
                setMode(next)
                warn('')
              }}
              options={[
                { value: 'variants', label: es ? 'Variantes A/B' : 'Variants A/B' },
                { value: 'models', label: es ? 'Modelos' : 'Models' },
                { value: 'sweep', label: es ? 'Barrido' : 'Sweep' },
              ]}
            />
          </ToolbarSlot>
          <SidebarSlot>
            <div className="model-side">
              <h3>{es ? 'Caso térmico' : 'Thermal case'}</h3>
              <p>{Object.values(state.dims).join(' × ')} mm</p>
              <p>
                {fireName[state.fire]} · {state.duration} min
              </p>
              <p>
                {(state.exposure ?? defaults).filter((e) => e === 'fire').length}{' '}
                {es ? 'caras expuestas' : 'exposed faces'}
              </p>
            </div>
          </SidebarSlot>
          {mode !== 'sweep' && <Timeline {...playback} />}
          {variants ? (
            <div className="compare-tools">
              <button
                className="lab-button"
                disabled={editing || !!error || !hasRows}
                onClick={() => replace({ ...state, report: undefined })}
              >
                {es ? 'Duplicar A' : 'Duplicate A'}
              </button>
              <input
                ref={input}
                hidden
                type="file"
                accept=".json,application/json"
                onChange={(e) => {
                  const f = e.target.files?.[0]
                  e.target.value = ''
                  if (f) void load(f)
                }}
              />
              <button className="lab-button" disabled={editing} onClick={() => input.current?.click()}>
                {es ? 'Abrir B' : 'Open B'}
              </button>
              {b && (
                <>
                  <button
                    className="lab-button lab-primary"
                    disabled={editing || !!conflict}
                    onClick={() => setDraft(b)}
                  >
                    {es ? 'Editar B' : 'Edit B'}
                  </button>
                  <button
                    className="lab-button"
                    disabled={editing}
                    onClick={() =>
                      download('calcina-B.json', new Blob([prettyProject(b)], { type: 'application/json' }))
                    }
                  >
                    {es ? 'Exportar B' : 'Export B'} · JSON
                  </button>
                </>
              )}
            </div>
          ) : (
            <div className="compare-tools">
              <label>
                {es ? 'Variante base' : 'Base variant'}{' '}
                <select
                  className="lab-field"
                  value={useB ? 'B' : 'A'}
                  onChange={(e) => setUseB(e.target.value === 'B')}
                >
                  <option>A</option>
                  {b && <option>B</option>}
                </select>
              </label>
              {editing && <p>{es ? 'B usa los últimos cambios aplicados.' : 'B uses the last applied settings.'}</p>}
            </div>
          )}
          {warning && <p role="alert">{warning}</p>}
          {conflict && b && (variants || useB) && (
            <section role="alert">
              <p>
                {es ? 'Comparación bloqueada. Diferencias térmicas' : 'Comparison blocked. Thermal differences'} ·{' '}
                {conflict}
              </p>
              <button
                className="lab-button"
                disabled={!!error}
                onClick={() => {
                  const next = { ...state, report: undefined, mechanical: (draft ?? b).mechanical }
                  const invalid = validate({ ...next, mechanical: b.mechanical }) || validate(next)
                  if (invalid) {
                    warn(invalid)
                    setDraft(next)
                    return
                  }
                  setB({ ...next, mechanical: b.mechanical })
                  if (draft) setDraft(next)
                  warn('')
                }}
              >
                {es ? 'Sincronizar B con A' : 'Sync B with A'}
              </button>
            </section>
          )}
          {error || !hasRows || !ready ? (
            <p role="status">{error || (!hasRows ? t.editor.empty : t.computing)}</p>
          ) : models && !hasFrp ? (
            <p>
              {es
                ? 'Selecciona una variante con barras longitudinales GFRP.'
                : 'Choose a variant with longitudinal GFRP bars.'}
            </p>
          ) : result?.error ? (
            <p role="alert">{result.error}</p>
          ) : (
            !blocked && request && !pair && <p>{t.computing}</p>
          )}
          {mode !== 'sweep' && !blocked && (
            <div className="compare-pair">
              <Detail state={base} label={models ? 'Bisby' : 'A'} inspect={inspect} result={pair?.a} />
              {models || b ? (
                <Detail
                  state={models ? base : (draft ?? b!)}
                  original={variants && draft ? b : undefined}
                  label={models ? 'Saafi' : 'B'}
                  inspect={inspect}
                  result={pair?.b}
                />
              ) : (
                <section>
                  <h3>{es ? 'Crear variante B' : 'Create variant B'}</h3>
                  <p>
                    {es
                      ? 'Duplica A o abre un proyecto con los mismos datos térmicos.'
                      : 'Duplicate A or open a project with matching thermal inputs.'}
                  </p>
                </section>
              )}
            </div>
          )}
          {variants && draft && (
            <VariantEditor
              draft={draft}
              change={setDraft}
              validate={validate}
              apply={() => {
                if (mismatch(draft)) return warn(mismatch(draft))
                setB(draft)
                setDraft(undefined)
                warn('')
              }}
              cancel={() => setDraft(undefined)}
            />
          )}
          {models && pair && <ModelFactors json={json} minute={minute} compare={compare} />}
          {pair && (
            <PairResults
              pair={pair}
              models={models}
              minute={minute}
              seek={playback.seek}
              slab={base.template === 'slab'}
            />
          )}
        </div>
      )}
      <Sweep capture={capture} restored={restored} source={useB&&b?"B":"A"}
        active={active && mode === 'sweep' && !blocked}
        base={useB && b ? b : state}
        compare={compare}
        replace={replace}
      />
    </>
  )
}
