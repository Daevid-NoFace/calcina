import init, { simulate, inspect } from './wasm/calcina_wasm.js'
import { openProject, readInspection, solverProject } from './builder'
import { differences } from './comparison'
import { rowsOf } from './reinforcement'
import { calculateStudy, kinds, type Studies } from './studies'
import { deviations, referenceResults, type Loaded, type RestoreMessage } from './reportBundle'

const post = (message: RestoreMessage) => self.postMessage(message)

// At most one progress message per 100 ms, plus always the final one.
let posted = -Infinity
function progress(done: number, total: number) {
  const now = performance.now()
  if (done < total && now - posted < 100) return
  posted = now
  post({ kind: 'progress', done, total })
}

self.onmessage = async ({ data }: MessageEvent<Loaded>) => {
  try {
    await init()
    function parse(text: string) {
      const result = openProject(text, inspect)
      if (!result.ok || !readInspection(inspect(text, false)).ok) throw Error('Invalid project')
      return result.state
    }
    const state = parse(data.a),
      b = data.b ? parse(data.b) : undefined
    const aJson = solverProject(state),
      bJson = b && solverProject(b)
    const { configs, fields, options, version, reference } = data
    const sim = simulate(aJson)
    try {
      const r = state.mechanical?.reinforcement
      const rows = rowsOf(r)
      const longitudinal = rows.some((x) => x.row.material?.type === 'gfrp')
      if (fields && !longitudinal) throw Error('Unexpected anchorage data')
      const supported = !!rows.length && (longitudinal || r?.stirrups?.material?.type !== 'gfrp')
      const check = supported ? JSON.parse(sim.check(aJson, fields)) : null
      if (supported) sim.trace(aJson, state.report?.minute ?? Math.min(60, sim.minutes))
      const studies: Studies = {}
      for (const k of kinds) {
        const c = configs[k]
        if (!c) continue
        if (
          (k === 'variants' || c.base === 'B') &&
          (!b || differences(state, b, readInspection(inspect(aJson, false)).defaults).length)
        )
          throw Error('Incompatible B')
        studies[k] = await calculateStudy(
          k,
          c,
          aJson,
          bJson,
          async (json, request) => sim.compare(json, String(request)),
          progress,
        )
      }
      const diff = deviations(
        reference,
        { frames: sim.frames, results: referenceResults(check, studies) },
        options.tolerances,
      )
      post({
        kind: 'done',
        restored: { a: data.a, b: data.b, fields, options, studies, version, differences: diff },
      })
    } finally {
      sim.free()
    }
  } catch (e) {
    post({ kind: 'error', message: String(e) })
  }
}
