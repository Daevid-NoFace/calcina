import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { beforeAll, expect, it } from 'vitest'
import { AciReport } from './AciReport'
import { readReport } from './report'
import { AciPanel } from './AciPanel'
import { ElementEditor } from './ElementEditor'
import { DocumentLanguage } from './i18n'
import { identified, rowsOf } from './reinforcement'
import { initSync, inspect, simulate } from './wasm/calcina_wasm.js'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./wasm/calcina_wasm_bg.wasm', import.meta.url)) })
})

const hybrid = () => JSON.parse(readFileSync(new URL('../../docs/examples/hybrid-astm.json', import.meta.url), 'utf8'))
const controls = { minute: 43, duration: 60, seek() {}, load() {}, edit() {}, slab: false }

it('displays the longitudinal modulus in GPa and reserves bend strength for stirrups', () => {
  const layout = identified(hybrid().reinforcement)
  const render = (target: string) => renderToStaticMarkup(
    <ElementEditor layout={layout} target={target} change={() => {}} validate={() => null} save={() => {}} close={() => {}} />)
  const row = render(rowsOf(layout)[0].id)
  expect(row).toContain('E_f [GPa]')
  expect(row).toContain('value="50"')
  expect(row).toContain('Tg [°C]')
  expect(row).not.toContain('f_fb')
  const links = render('links')
  expect(links).toContain('f_fb [MPa]')
  expect(links).toContain('value="450"')
  expect(links).not.toContain('Tg [°C]')
})

it.each(['es', 'en'] as const)('shows independent anchorage and partial shear results in %s', lang => {
  const project = hybrid()
  project.actions = { m_ed_fi_knm: 150, v_ed_fi_kn: 75 }
  delete project.reinforcement.stirrups.f_fb_mpa
  const json = JSON.stringify(project)
  const mesh = inspect(json, true)
  const sim = simulate(json)
  try {
    const start = Array(61).fill(null)
    start[43] = Array(mesh.nodes_count).fill(125)
    const data = JSON.parse(sim.check(json, JSON.stringify({ start })))
    const html = renderToStaticMarkup(<DocumentLanguage lang={lang}>
      <AciPanel {...controls} imported unsupported={false} data={data} />
    </DocumentLanguage>)
    const report = readReport({ minute: 43 }, 60, lang)
    const trace = JSON.parse(sim.trace(json, 43))
    const paper = renderToStaticMarkup(<DocumentLanguage lang={lang}>
      {['summary', 'C', 'E', 'F'].map(part =>
        <AciReport key={part} part={part} data={data} report={report} bars={[]} trace={trace} slab={false} />)}
    </DocumentLanguage>)
    expect(paper).toContain('23.86 min')
    expect(paper).toContain('1/61')
    expect(paper).toContain('0/61')
    expect(paper).toContain(lang === 'es' ? 'Tg alcanzada' : 'Tg reached')
    expect(paper).toContain('ΣF')
    expect(paper).toContain('f_fb')
    expect(html).toContain('23.86 min')
    expect(html).toContain(lang === 'es' ? 'Indeterminado' : 'Indeterminate')
    expect(html).toContain('f_fb')
    expect(html).toContain('125.0 °C')
    expect(html).toContain('1/61')
    expect(html).toContain('0/61')
    expect(html).toContain(lang === 'es' ? 'Primera observación ≥ Tg · 43 min' : 'First observation ≥ Tg · 43 min')
  } finally {
    sim.free()
    mesh.free()
  }
})

it('explains why GFRP stirrups alone have no mechanical result', () => {
  const html = renderToStaticMarkup(<DocumentLanguage lang="en">
    <AciPanel {...controls} imported={false} unsupported />
  </DocumentLanguage>)
  expect(html).toContain('Thermal analysis remains available')
  expect(html).not.toContain('<table')
})
