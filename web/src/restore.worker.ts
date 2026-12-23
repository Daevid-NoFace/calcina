import init, { simulate, inspect } from './wasm/calcina_wasm.js'
import { openProject, readInspection, solverProject } from './builder'
import { differences } from './comparison'
import { rowsOf } from './reinforcement'
import { calculateStudy, kinds, type Studies } from './studies'
import { deviations, referenceResults, type Loaded, type Restored } from './reportBundle'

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
        studies[k] = await calculateStudy(k, c, aJson, bJson, async (json, request) =>
          sim.compare(json, String(request)),
        )
      }
      const diff = deviations(
        reference,
        { frames: sim.frames, results: referenceResults(check, studies) },
        options.tolerances,
      )
      self.postMessage({
        a: data.a,
        b: data.b,
        fields,
        options,
        studies,
        version,
        differences: diff,
      } satisfies Restored)
    } finally {
      sim.free()
    }
  } catch (e) {
    self.postMessage({ error: String(e) })
  }
}
