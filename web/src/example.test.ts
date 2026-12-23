import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { openProject } from './builder'
import { exampleProject } from './example'
import { initSync, inspect } from './wasm/calcina_wasm.js'

it('prepares the worked example in the visitor language, without identity', () => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
  for (const lang of ['es', 'en'] as const) {
    const opened = openProject(exampleProject(), inspect, lang)
    if (!opened.ok) throw new Error(opened.code)
    expect(opened.state.report).toMatchObject({ identity: undefined, language: lang, minute: 105 })
    expect(opened.state.report?.pins).toHaveLength(4)
  }
})
