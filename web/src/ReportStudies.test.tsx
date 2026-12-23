import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { DocumentLanguage } from './i18n'
import { Reproduction, type Session } from './ReportStudies'
import { defaults } from './studies'

const huge = { ...defaults.tolerances, temperature: 1e300 }

function render(lang: 'es' | 'en', tolerances = defaults.tolerances, restored = true) {
  const options = { ...defaults, tolerances }
  const session = {
    options,
    restored: restored ? { options, differences: [], version: '0.0.0' } : undefined,
  } as unknown as Session
  return renderToStaticMarkup(
    <DocumentLanguage lang={lang}>
      <Reproduction session={session} />
    </DocumentLanguage>,
  )
}

it('flags a restored ZIP whose tolerances are not the defaults', () => {
  expect(render('es', huge)).toContain(
    'El ZIP trae tolerancias distintas de las predeterminadas (0,1 °C · 0,01 kN·m · 0,01 kN · 0,01 min).',
  )
  expect(render('en', huge)).toContain(
    'This ZIP uses tolerances other than the defaults (0.1 °C · 0.01 kN·m · 0.01 kN · 0.01 min).',
  )
})

it('stays quiet with default tolerances or without a restored ZIP', () => {
  expect(render('en')).not.toContain('role="note"')
  expect(render('en', huge, false)).not.toContain('role="note"')
})
