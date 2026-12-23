import { expect, it } from 'vitest'
import { unzipSync, zipSync } from 'fflate'
import { initialState, solverProject } from './builder'
import { readReport } from './report'
import { deviations, pack, projectFile, unpack } from './reportBundle'
import { calculateStudy, defaults, relevant, staleStudies, studyKey, type Options, type StudyConfig } from './studies'

const reference = { frames: new Float32Array([20, 50]), results: { check: null } }
const state = { ...initialState, report: { ...readReport({}, 60, 'es'), identity: { author: 'private' } } }
const a = projectFile(state, true)
const input = { a, b: a, options: defaults, configs: {} }

it('keeps the original project private by default and restores numeric fields', async () => {
  expect(projectFile(state, false)).toContain('private')
  expect(a).not.toContain('private')
  const zip = await pack({ ...input, fields: '{"start":[null],"filename":"private"}' }, reference, 'test')
  const result = await unpack(zip)
  expect(result).toMatchObject({ ...input, version: 'test', reference })
  expect(result.fields).toBe('{"start":[null]}')
})

it('rejects changed payloads, unexpected entries and truncated archives', async () => {
  const zip = await pack(input, reference, 'test')
  const files = unzipSync(zip)
  files['A.json'][0] ^= 1
  await expect(unpack(zipSync(files, { level: 0 }))).rejects.toThrow()
  await expect(unpack(zipSync({ ...unzipSync(zip), '../file': new Uint8Array(1) }, { level: 0 }))).rejects.toThrow()
  await expect(unpack(zip.slice(0, 20))).rejects.toThrow()
})

it('converts N and Nm to display units, checks exact states and finds the worst node', () => {
  const original = { ...reference, results: { moment: 10000, resistance_n: 5000, status: 'below_tg', minute: 3 } }
  const changed = {
    frames: new Float32Array([20.01, 50.2]),
    results: { moment: 10009, resistance_n: 5011, status: 'reached', minute: 3.005 },
  }
  const differences = deviations(original, changed, defaults.tolerances)
  expect(differences.filter((d) => d.outside).map((d) => d.path)).toEqual(['temperature_c.1', 'resistance_n', 'status'])
  expect(differences.find((d) => d.path === 'moment')?.delta).toBeCloseTo(0.009)
  expect(deviations(original, original, defaults.tolerances)).toEqual([])
})

it('blocks only selected studies after a change or an incompatible base', () => {
  const json = solverProject(state)
  const config = { base: 'B' } as const
  const studies = { models: { config, key: studyKey('models', config, json, json) } }
  const options: Options = { ...defaults, include: ['models'] }
  expect(staleStudies(studies, options, state, state)).toEqual([])
  expect(staleStudies(studies, options, state, state, true)).toEqual(['models'])
  expect(staleStudies(studies, options, state, { ...state, duration: '90' })).toEqual(['models'])
  expect(staleStudies(studies, defaults, state)).toEqual([])
})

it('replays only observed samples and selects endpoints, extrema and invalid cases', async () => {
  const config: StudyConfig = {
    base: 'A',
    target: { parameter: 'f_ck_mpa' },
    values: [1, 2, 3, 4, 5, 6, 7, 8],
    count: 7,
  }
  const { samples } = await calculateStudy('sweep', config, a, undefined, async (_, request) => {
    const { values } = JSON.parse(String(request))
    return JSON.stringify(
      values.map((value: number) =>
        value === 4
          ? { value, error: 'invalid' }
          : { value, times: { first: { status: 'failed', minute: [0, 5, 1, 3, 0, 9, 7, 6][value] } } },
      ),
    )
  })
  expect(samples).toHaveLength(7)
  expect(relevant(samples!).map((s) => s.value)).toEqual([1, 2, 4, 5, 7])
  await expect(pack({ ...input, configs: { sweep: { ...config, count: 9 } } }, reference, 'test')).rejects.toThrow()
})

it('reports sweep progress up to the total and only for sweeps', async () => {
  const compare = async (_: string, request: unknown) => JSON.stringify(JSON.parse(String(request)).values ?? {})
  const run = async (count: number) => {
    const seen: [number, number][] = []
    const config: StudyConfig = { base: 'A', values: [1, 2, 3, 4, 5, 6, 7, 8], count }
    await calculateStudy('sweep', config, a, undefined, compare, (done, total) => seen.push([done, total]))
    return seen
  }
  expect(await run(7)).toEqual([
    [4, 7],
    [7, 7],
  ])
  expect(await run(8)).toEqual([
    [4, 8],
    [8, 8],
  ])
  const unused: number[] = []
  await calculateStudy('models', { base: 'A' }, a, undefined, compare, (done) => unused.push(done))
  expect(unused).toEqual([])
})
