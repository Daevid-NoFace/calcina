import { describe, expect, it } from 'vitest'
import { en } from './i18n/en'
import { es } from './i18n/es'

type Tree = { [k: string]: string | Tree }
/** Dotted paths of every leaf, with its value. */
const leaves = (o: Tree, prefix = ''): [string, string][] =>
  Object.entries(o).flatMap(([k, v]) =>
    typeof v === 'string' ? [[prefix + k, v] as [string, string]] : leaves(v, `${prefix}${k}.`),
  )

describe('i18n', () => {
  it('es and en have exactly the same keys, deep', () => {
    expect(leaves(en).map(([k]) => k).sort()).toEqual(leaves(es).map(([k]) => k).sort())
  })

  it('has no empty strings', () => {
    for (const [k, v] of [...leaves(es), ...leaves(en)]) expect(v.trim(), k).not.toBe('')
  })
})
