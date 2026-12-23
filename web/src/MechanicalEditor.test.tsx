import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { initialState, switchTemplate } from './builder'
import { DocumentLanguage } from './i18n'
import { MechanicalEditor } from './MechanicalEditor'

it.each([
  ['rect', 'en', 'Moment', 'Shear', 'kN·m', 'kN'],
  ['tee', 'es', 'Momento', 'Cortante', 'kN·m', 'kN'],
  ['slab', 'en', 'Moment', 'Shear', 'kN·m/m', 'kN/m'],
  ['slab', 'es', 'Momento', 'Cortante', 'kN·m/m', 'kN/m'],
] as const)('shows consistent input, helper and preview units for %s in %s', (template, lang, moment, shear, m, v) => {
  const html = renderToStaticMarkup(
    <DocumentLanguage lang={lang}>
      <MechanicalEditor
        state={switchTemplate(initialState, template)}
        tab="actions"
        selected=""
        errorPath=""
        setTab={() => {}}
        select={() => {}}
        update={() => {}}
        accepts={() => true}
      />
    </DocumentLanguage>,
  )
  expect(html).toContain(`aria-label="${moment} MEd,fi [${m}]"`)
  expect(html).toContain(`aria-label="${shear} VEd,fi [${v}]"`)
  expect(html).toContain(`aria-label="MEd [${m}]"`)
  expect(html).toContain(`aria-label="VEd [${v}]"`)
  expect(html).toContain(`MEd,fi = — ${m} · VEd,fi = — ${v}`)
})

it.each([false, true])('gates row placement on section inspection readiness (%s)', thermalReady => {
  const html = renderToStaticMarkup(
    <DocumentLanguage lang="en">
      <MechanicalEditor
        state={initialState}
        tab="reinforcement"
        errorPath=""
        thermalReady={thermalReady}
        setTab={() => {}}
        select={() => {}}
        update={() => {}}
        accepts={() => true}
      />
    </DocumentLanguage>,
  )
  const button = html.match(/<button[^>]*aria-label="Add row"[^>]*>/)?.[0]
  expect(button).toBeDefined()
  expect(button?.includes('disabled')).toBe(!thermalReady)
})
