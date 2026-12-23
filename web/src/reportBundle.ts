import { strFromU8, strToU8, unzipSync, zipSync } from 'fflate'
import { prettyProject, type BuilderState } from './builder'
import { defaults, kinds, type Options, type Studies, type StudyConfig } from './studies'

type Tolerances = Options['tolerances']
export type Configs = Partial<Record<(typeof kinds)[number], StudyConfig>>
export type PackageInput = { a: string; b?: string; fields?: string; options: Options; configs: Configs }
export type Reference = { frames: Float32Array; results: unknown }
export type Loaded = PackageInput & { version: string; reference: Reference }
export type Difference = { path: string; original: string; current: string; delta?: number; outside: boolean }
export type Restored = {
  a: string
  b?: string
  fields?: string
  options: Options
  studies: Studies
  differences: Difference[]
  version: string
}
/** What the restore worker posts back. */
export type RestoreMessage =
  | { kind: 'done'; restored: Restored }
  | { kind: 'error'; message: string }
  | { kind: 'progress'; done: number; total: number }
export const maxBytes = 256 * 1024 * 1024
const validNames = ['A.json', 'B.json', 'fields.json', 'settings.json', 'reference.json', 'temperatures.f32']
function ensure(ok: unknown): asserts ok {
  if (!ok) throw Error('Invalid Calcina archive')
}
export function projectFile(state: BuilderState, anonymous: boolean) {
  return prettyProject(
    anonymous && state.report ? { ...state, report: { ...state.report, identity: undefined } } : state,
  )
}
export function referenceResults(check: unknown, studies: Studies) {
  return {
    check,
    ...Object.fromEntries(kinds.flatMap((k) => (studies[k] ? [[k, studies[k]?.pair ?? studies[k]?.samples]] : []))),
  }
}
function keys(value: object, allowed: string[]) {
  ensure(Object.keys(value).every((key) => allowed.includes(key)))
}
function validateOptions(options: Options, configs: Configs) {
  keys(options, ['include', 'full', 'tolerances'])
  keys(options.tolerances, Object.keys(defaults.tolerances))
  ensure(
    Array.isArray(options.include) &&
      new Set(options.include).size === options.include.length &&
      typeof options.full === 'boolean',
  )
  for (const k of options.include) ensure(kinds.includes(k) && configs[k])
  for (const key of Object.keys(defaults.tolerances) as (keyof Tolerances)[]) {
    const v = options.tolerances[key]
    ensure(Number.isFinite(v) && v >= 0)
  }
  for (const [name, c] of Object.entries(configs)) {
    ensure(kinds.some((k) => k === name) && ['A', 'B'].includes(c.base))
    keys(c, name === 'sweep' ? ['base', 'target', 'values', 'count'] : ['base'])
    if (name === 'variants') ensure(c.base === 'A')
    if (name === 'sweep') {
      ensure(c.target && ['a_mm', 'diameter_mm', 'n', 'f_ck_mpa', 'f_fu_mpa'].includes(c.target.parameter))
      keys(c.target, c.target.parameter === 'f_ck_mpa' ? ['parameter'] : ['parameter', 'face', 'row'])
      if (c.target.parameter !== 'f_ck_mpa')
        ensure(
          (c.target.face === 'top' || c.target.face === 'bottom') &&
            Number.isInteger(c.target.row) &&
            c.target.row! >= 0,
        )
      ensure(Array.isArray(c.values) && c.values.every(Number.isFinite) && c.values.length <= 10000)
      ensure(Number.isInteger(c.count) && c.count! > 0 && c.count! <= c.values.length)
    }
  }
}
async function digest(bytes: Uint8Array) {
  const hash = await crypto.subtle.digest('SHA-256', bytes.slice())
  return Array.from(new Uint8Array(hash), (v) => v.toString(16).padStart(2, '0')).join('')
}
export async function pack(input: PackageInput, reference: Reference, version: string) {
  const { a, b, fields, options, configs } = input
  validateOptions(options, configs)
  const files: Record<string, Uint8Array> = {
    'A.json': strToU8(a),
    'settings.json': strToU8(JSON.stringify({ options, configs })),
    'reference.json': strToU8(JSON.stringify(reference.results)),
    'temperatures.f32': new Uint8Array(reference.frames.slice().buffer),
  }
  if (b) files['B.json'] = strToU8(b)
  if (fields) {
    const { start, end } = JSON.parse(fields)
    files['fields.json'] = strToU8(JSON.stringify({ start, end }))
  }
  const hashes: Record<string, string> = {}
  for (const [name, bytes] of Object.entries(files)) hashes[name] = await digest(bytes)
  files['manifest.json'] = strToU8(JSON.stringify({ format: 1, version, hashes }, null, 2))
  const zip = zipSync(files, { level: 0, mtime: new Date(2000, 0, 1) })
  ensure(zip.byteLength <= maxBytes)
  return zip
}
export async function unpack(bytes: Uint8Array): Promise<Loaded> {
  ensure(bytes.byteLength <= maxBytes)
  let total = 0
  const names = new Set<string>()
  const files = unzipSync(bytes, {
    filter: (f) => {
      total += f.originalSize
      ensure(
        f.compression === 0 &&
          f.size === f.originalSize &&
          total <= maxBytes &&
          !names.has(f.name) &&
          (validNames.includes(f.name) || f.name === 'manifest.json'),
      )
      names.add(f.name)
      return true
    },
  })
  function read(name: string) {
    ensure(files[name]?.length)
    return strFromU8(files[name])
  }
  const manifest = JSON.parse(read('manifest.json'))
  ensure(manifest.format === 1 && typeof manifest.version === 'string' && manifest.version.length < 100)
  ensure(Object.keys(manifest.hashes).length === names.size - 1)
  for (const name of names) if (name !== 'manifest.json') ensure(manifest.hashes[name] === (await digest(files[name])))
  const { options, configs } = JSON.parse(read('settings.json'))
  validateOptions(options, configs)
  const frames = files['temperatures.f32']
  ensure(frames?.length && frames.length % 4 === 0)
  const results = JSON.parse(read('reference.json'))
  ensure(results && typeof results === 'object' && Object.hasOwn(results, 'check'))
  return {
    a: read('A.json'),
    b: files['B.json'] && read('B.json'),
    fields: files['fields.json'] && read('fields.json'),
    options,
    configs,
    version: manifest.version,
    reference: { frames: new Float32Array(frames.slice().buffer), results },
  }
}

/** Compare archived solver output in display units. Retain the largest nodal deviation. */
export function deviations(original: Reference, current: Reference, t: Tolerances) {
  const diffs: Difference[] = []
  function compare(path: string, a: unknown, b: unknown) {
    if (a === b) return
    if (a && b && typeof a === 'object' && typeof b === 'object') {
      const left = a as Record<string, unknown>,
        right = b as Record<string, unknown>
      for (const k of new Set([...Object.keys(left), ...Object.keys(right)]))
        compare(path ? path + '.' + k : k, left[k], right[k])
      return
    }
    const numeric = typeof a === 'number' && typeof b === 'number'
    const scale = /(?:^|\.)(moment|resistance_n|shear_n|sagging_nm|hogging_nm)$/.test(path) ? 1000 : 1
    const tolerance = /(temperature|_c\b)/.test(path)
      ? t.temperature
      : path.includes('moment') || path.endsWith('_nm')
        ? t.moment
        : /resistance_n|shear_n/.test(path)
          ? t.shear
          : path.includes('minute') || path.endsWith('_min')
            ? t.time
            : 0
    const delta = numeric ? (b - a) / scale : undefined
    diffs.push({
      path,
      original: String(numeric ? a / scale : a),
      current: String(numeric ? b / scale : b),
      delta,
      outside: delta == null || Math.abs(delta) > tolerance,
    })
  }
  ensure(original.frames.length === current.frames.length)
  let max = 0
  for (let i = 0; i < original.frames.length; i++) {
    ensure(Number.isFinite(original.frames[i]) && Number.isFinite(current.frames[i]))
    if (Math.abs(original.frames[i] - current.frames[i]) > Math.abs(original.frames[max] - current.frames[max])) max = i
  }
  compare('temperature_c.' + max, original.frames[max], current.frames[max])
  compare('', original.results, current.results)
  return diffs.sort((a, b) => Number(b.outside) - Number(a.outside))
}
