import { solverProject, type BuilderState } from './builder'
import type { Compare, Pair, Sample, Target } from './comparison'

export const kinds = ['variants', 'models', 'sweep'] as const
export type Kind = (typeof kinds)[number]
export type StudyConfig = { base: 'A' | 'B'; target?: Target; values?: number[]; count?: number }
export type Study = { config: StudyConfig; key: string; pair?: Pair; samples?: Sample[] }
export type Studies = Partial<Record<Kind, Study>>
export type Options = {
  include: Kind[]
  full: boolean
  tolerances: { temperature: number; moment: number; shear: number; time: number }
}
export const defaults: Options = {
  include: [],
  full: false,
  tolerances: { temperature: 0.1, moment: 0.01, shear: 0.01, time: 0.01 },
}
export function studyKey(kind: Kind, c: StudyConfig, a: string, b?: string) {
  return JSON.stringify([
    kind,
    c,
    kind === 'variants' || c.base === 'A' ? a : null,
    kind === 'variants' || c.base === 'B' ? b : null,
  ])
}
export function staleStudies(studies: Studies, options: Options, a: BuilderState, b?: BuilderState, conflict = false) {
  const json = solverProject(a),
    other = b && solverProject(b)
  return options.include.filter((k) => {
    const s = studies[k]
    return (
      !s || (conflict && (k === 'variants' || s.config.base === 'B')) || s.key !== studyKey(k, s.config, json, other)
    )
  })
}
export async function calculateStudy(
  kind: Kind,
  config: StudyConfig,
  a: string,
  b: string | undefined,
  compare: Compare,
  progress?: (done: number, total: number) => void,
): Promise<Study> {
  const json = config.base === 'A' ? a : b
  if (!json || (kind === 'variants' && !b)) throw Error('Missing B')
  const key = studyKey(kind, config, a, b)
  if (kind === 'sweep') {
    const samples: Sample[] = []
    const values = config.values!.slice(0, config.count)
    for (let i = 0; i < values.length; i += 4) {
      const text = await compare(json, JSON.stringify({ ...config.target, kind, values: values.slice(i, i + 4) }))
      samples.push(...JSON.parse(text))
      progress?.(Math.min(i + 4, values.length), values.length)
    }
    return { key, config, samples }
  }
  const request = kind === 'variants' ? { kind, project: JSON.parse(b!) } : { kind }
  return { key, config, pair: JSON.parse(await compare(json, JSON.stringify(request))) }
}

export function relevant(samples: Sample[]) {
  const indices = new Set([0, samples.length - 1])
  let low = Infinity,
    high = -Infinity,
    min = -1,
    max = -1
  const errors = new Set<string>()
  samples.forEach((s, i) => {
    const f = s.times?.first
    if (f?.status === 'failed') {
      if (f.minute < low) {
        low = f.minute
        min = i
      }
      if (f.minute > high) {
        high = f.minute
        max = i
      }
    }
    if (s.error && !errors.has(s.error)) {
      errors.add(s.error)
      indices.add(i)
    }
    const prior = samples[i - 1]
    if (
      prior?.times &&
      s.times &&
      (prior.times.governing !== s.times.governing || prior.times.first?.status !== f?.status)
    ) {
      indices.add(i - 1)
      indices.add(i)
    }
  })
  indices.add(min)
  indices.add(max)
  return samples.filter((_, i) => indices.has(i))
}
