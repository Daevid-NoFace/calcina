// Design study only. All three views share the same report and minute.
const $ = (id) => document.getElementById(id)
const paths = {
  print: 'M6 9V3h12v6M6 17H3V9h18v8h-3M6 14h12v7H6zM17 11h1',
  tune: 'M3 6h5m5 0h8M3 18h10m5 0h3M8 4h5v4H8zM13 16h5v4h-5z',
  list: 'M8 5h13M8 12h13M8 19h13M3 5h1M3 12h1M3 19h1',
  doc: 'M5 3h10l4 4v14H5zM14 3v5h5M8 12h8M8 16h8',
  alert: 'M12 3 2 21h20L12 3zM12 9v5m0 3v.1',
  clock: 'M12 7v5l4 2M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0',
  close: 'M5 5l14 14m0-14L5 19',
  arrow: 'M3 12h17m-7-7 7 7-7 7',
  check: 'M4 13l5 5L20 6',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3',
}
const icon = (key) =>
  `<svg aria-hidden="true" class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[key]}"/></svg>`
const btn = (label, action, cls = '', on) =>
  `<button class="${cls}" onclick="${action}" ${on === undefined ? '' : 'aria-pressed="' + on + '"'}>${label}</button>`
const esc = (s) =>
  s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')
const S = {
  variant: [1, 2, 3].includes(+location.hash[2]) ? +location.hash[2] : 1,
  t: 45,
  mode: 0,
  en: false,
  a4: false,
  both: false,
  focus: 0,
  dir: 0,
  annex: [1, 1, 1, 1, 1, 0],
  methods: [1, 1, 1],
  identity: ['Edificio Norte', 'V-03', '', ''],
  current: 'summary',
}
const L = (es, en) => (S.en ? en : es)
const fmt = (x, n = 2) => Number(x).toFixed(n).replace('.', L(',', '.')).replace('-', '−')
const mm = (x) => fmt(x, 1) + ' mm'
const amber = '#bb461d',
  blue = '#1d4ed8',
  teal = '#007c79',
  ink = '#19324d',
  gray = '#5d7087'
const names = () =>
  L(
    [
      'Modelo térmico',
      'Validación',
      'Temperaturas',
      'Flexión y equilibrio',
      'Cortante',
      'Desarrollo matemático',
    ],
    [
      'Thermal model',
      'Validation',
      'Temperatures',
      'Bending and equilibrium',
      'Shear',
      'Detailed calculations',
    ],
  )
const methods = () =>
  L(['Isoterma de 500 °C', 'Método de zonas', 'Cortante'], ['500 °C isotherm', 'Zone method', 'Shear'])
const examples = [
  'Con acciones',
  'Sin acciones',
  'Solo térmico',
  'Armadura inválida',
  'Resultado parcial',
  'Momento nulo',
  'Momento negativo',
]
const key = (i) => 'ABCDEF'[i]
const thermal = () => [2, 3].includes(S.mode)
const demand = () => ![1, 2, 3].includes(S.mode)
const moment = () => demand() && S.mode !== 5
const negative = () => S.mode === 6
const dirs = () => (!moment() || S.both ? [0, 1] : [+negative()])
const caseId = () => (!moment() ? 2 : +negative())
const allowed = (i) => !thermal() || i < 2
const enabled = (i) => allowed(i) && S.annex[i]
const warning = (text, cls = '') => `<div class="warn ${cls}">${icon('alert')}<div>${text}</div></div>`
const table = (heads, rows) =>
  `<div class="scroll"><table><thead><tr>${heads.map((h) => '<th>' + h + '</th>').join('')}</tr></thead><tbody>${rows.map((r) => '<tr>' + r.map((v) => '<td>' + v + '</td>').join('') + '</tr>').join('')}</tbody></table></div>`
const pair = (title, v) => `<div class="spread"><small>${title}</small><b>${v}</b></div>`
const seg = (labels, k) =>
  `<div class="switch">${labels.map((v, i) => btn(v, `change('${k}',${!!i})`, '', S[k] === !!i)).join('')}</div>`
const range = () =>
  `<div class="range"><div class="spread"><b class="row">${icon('clock')} Minuto</b><output>${S.t} min</output></div><div><input aria-label="Minuto de cálculo" type="range" min="0" max="60" value="${S.t}" oninput="seek(this.value)"><div class="spread scale"><span>0</span><span>15</span><span>30</span><span>45</span><span>60</span></div></div></div>`
let frames, checks, pages
const frame = () => frames[S.t]
const gas = (t) => 20 + 345 * Math.log10(8 * t + 1)
const labels = ['Proyecto', 'Elemento', 'Autor', 'Observaciones']
function settings() {
  const selected = S.annex.reduce((n, _, i) => n + Number(enabled(i)), 0)
  return `<div class="panel">
  <div class="group">${range()}</div>
  <div class="group">
    <div class="spread"><b>Idioma del informe</b>${seg(['ES', 'EN'], 'en')}</div>
    <label class="field">Sentidos de flexión<select onchange="change('both',this.value==='1')" ${!moment() ? 'disabled' : ''}>
    <option value="0">Automático · ${negative() ? 'negativo' : 'positivo'}</option><option value="1" ${S.both || !moment() ? 'selected' : ''}>Ambos sentidos</option></select></label>
  </div>
  <details class="group" ${S.edit ? 'open' : ''} ontoggle="if(this.isConnected) S.edit=this.open"><summary>Identificación</summary>
    ${labels.map((k, i) => `<label class="field">${k}${i === 3 ? `<textarea rows="3" oninput="identify(3,this.value)">${esc(S.identity[i])}</textarea>` : `<input value="${esc(S.identity[i])}" oninput="identify(${i},this.value)">`}</label>`).join('')}
    <small class="row" style="margin-top:12px">${icon('lock')} Solo en el archivo y la memoria. Se excluye del enlace compartido.</small>
  </details>
  <div class="group">
    <div class="spread"><h3>Anexos</h3><small>${selected} de 6</small></div>
    <div class="tick" style="color:#536780">${icon('lock')} Resumen ejecutivo</div>
    ${namesES.map((name, i) => `<label class="tick ${allowed(i) ? '' : 'off'}"><input type="checkbox" ${enabled(i) ? 'checked' : ''} ${allowed(i) ? '' : 'disabled'} onchange="toggle('annex',${i})"><i>${key(i)}</i><span>${name}</span></label>`).join('')}
    ${enabled(5) ? `<div class="subchecks">${['Isoterma de 500 °C', 'Método de zonas', 'Cortante'].map((m, i) => `<label class="tick"><input type="checkbox" ${S.methods[i] ? 'checked' : ''} onchange="toggle('methods',${i})">${m}</label>`).join('')}</div>` : ''}
    <div class="spread" style="margin-top:9px">${btn('Todos', 'allAnnexes(1)', 'link')}${btn('Solo resumen', 'allAnnexes(0)', 'link')}</div>
  </div></div>`
}
const namesES = names()
function navigation() {
  return `<div class="toc"><h3>Índice</h3>${pages.map(([id, title]) => btn(`<i>${id.length === 1 ? id : '·'}</i>${title}<span>${pagesById[id]}</span>`, `jump('${id}')`, '', id === S.current)).join('')}${btn(icon('tune') + ' Configurar', 'openDrawer()', 'link')}</div>`
}
function controls() {
  const v = S.variant
  document.body.className = 'b' + v + (S.a4 ? ' a4' : ' cont')
  $('variants').innerHTML =
    `<strong>M3.12 · Mockups</strong>${['B1 · Configurador', 'B2 · Lectura', 'B3 · Revisión'].map((l, i) => btn(l, `variant(${i + 1})`, '', v === i + 1)).join('')}<label for="scenario">Ejemplo</label><select aria-label="Ejemplo" id="scenario" onchange="change('mode',+this.value)">${examples.map((x, i) => `<option value="${i}" ${i === S.mode ? 'selected' : ''}>${x}</option>`).join('')}</select>`
  $('lab').innerHTML =
    `<img src="../../web/public/calcina-logo-light.svg" alt="Calcina"><div class="row">${['Modelado', 'Análisis térmico', 'Resistencia'].map((x, i) => `<a target="_blank" rel="noopener" href="m3.html#B-${[0, 3, 1][i]}">${x}</a>`).join('')}<b>Memoria</b></div>${btn(icon('print') + ' Imprimir / PDF', 'window.print()', 'primary')}`
  const views = seg([icon('list') + ' Continua', icon('doc') + ' A4'], 'a4')
  const config = btn(icon('tune') + ' Ajustes', 'openDrawer()', v === 2 ? '' : 'mobile')
  const picker = `<select aria-label="Ir a sección" onchange="jump(this.value)">${pages.map(([id, title]) => `<option value="${id}" ${S.current === id ? 'selected' : ''}>${id.length === 1 ? id + ' · ' : ''}${title}</option>`).join('')}</select>`
  $('controls').innerHTML =
    `<div class="spread toolbar">${v === 1 ? `<h2>Memoria de cálculo</h2>` : v === 2 ? picker : `<h2>Revisión de cálculo</h2>`}${config}${v !== 1 ? range() : ''}<div class="row">${v === 1 ? `<span class="wide">${picker}</span>` : ''}<small class="wide">${pageCount} págs. · ${S.en ? 'EN' : 'ES'}</small>${views}</div></div>`
  $('left').innerHTML = v === 1 ? settings() : v === 3 ? navigation() : ''
  $('right').innerHTML = v === 3 ? inspector() : ''
}
function openDrawer(inspect = false) {
  $('drawer').innerHTML =
    `<div class="group spread"><b>${inspect ? 'Detalle de cálculo' : 'Configurar memoria'}</b>${btn(icon('close') + ' Cerrar', "$('drawer').close()")}</div>` +
    (inspect ? inspector() : settings())
  if (!$('drawer').open) $('drawer').showModal()
}
function identify(i, value) {
  S.identity[i] = value
  documentView()
}
function seek(value) {
  S.t = +value
  document.querySelectorAll('.range output').forEach((el) => (el.textContent = value + ' min'))
  document.querySelectorAll('.range input').forEach((el) => (el.value = value))
  documentView()
  if (S.variant === 3) $('right').innerHTML = inspector()
}
function variant(i) {
  S.variant = i
  location.hash = 'B' + i
  S.current = 'summary'
  render()
  scrollTo(0, 0)
}
function change(k, v) {
  S[k] = v
  if (k === 'mode') S.current = 'summary'
  if (k === 'mode' || k === 'both') S.dir = +negative()
  render()
}
function toggle(group, i) {
  S[group][i] = +!S[group][i]
  if (group === 'methods' && !S.methods.some(Boolean)) S.annex[5] = 0
  if (enabled(5) && !S.methods.some(Boolean)) S.methods.fill(1)
  render()
}
function allAnnexes(value) {
  S.annex.fill(value)
  if (value) S.methods.fill(1)
  render()
}
function jump(id) {
  $('drawer').close()
  S.current = id
  document.getElementById(id)?.scrollIntoView()
  if (S.variant === 3) $('left').innerHTML = navigation()
  document.querySelectorAll('#controls select').forEach((el) => (el.value = id))
}
function focusRow(i, d = S.dir) {
  S.dir = d
  S.focus = i
  documentView()
  $('right').innerHTML = inspector()
  if (innerWidth <= 950) openDrawer(true)
}
function render() {
  const y = $('drawer').scrollTop
  documentView()
  controls()
  if ($('drawer').open) {
    openDrawer()
    $('drawer').scrollTop = y
  }
}
const svg = (w, h, body, label = '') =>
  `<svg role="img" aria-label="${label}" viewBox="0 0 ${w} ${h}" xmlns="http://www.w3.org/2000/svg">${body}</svg>`
const text = (x, y, s, size = 12, color = gray, align = 'start') =>
  `<text x="${x}" y="${y}" font-size="${size}" text-anchor="${align}" fill="${color}">${s}</text>`
const line = (x, y, u, v, c = gray, dash = '', width = 1) =>
  `<path d="M${x} ${y}L${u} ${v}" fill="none" stroke="${c}" stroke-width="${width}" stroke-dasharray="${dash}"/>`
const dot = (x, y, c, r = 3) =>
  `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" stroke="white" stroke-width="1.5"/>`
const heatCache = new Map()
function raster() {
  if (heatCache.has(S.t)) return heatCache.get(S.t)
  const c = document.createElement('canvas'),
    ctx = c.getContext('2d')
  c.width = 31
  c.height = 51
  const stops = [
    [22, 43, 91],
    [39, 89, 158],
    [49, 170, 194],
    [155, 213, 191],
    [246, 222, 127],
    [248, 146, 49],
    [211, 66, 33],
    [145, 23, 48],
  ]
  frame().heat.forEach((v, i) => {
    const x = Math.min((v / 1000) * 7, 6.999),
      a = Math.floor(x)
    ctx.fillStyle =
      'rgb(' + stops[a].map((n, j) => Math.round(n + (stops[a + 1][j] - n) * (x - a))).join(',') + ')'
    ctx.fillRect(i % 31, 50 - Math.floor(i / 31), 1, 1)
  })
  const src = c.toDataURL()
  heatCache.set(S.t, src)
  return src
}
function section(kind = 'heat', d = 0, compact = false) {
  const f = frame().flex[d],
    heat = kind === 'heat',
    legs = kind === 'legs'
  const axis = 500 - f.y + (d % 2 ? -1 : 1) * f.neutral
  const body = `<rect width="300" height="500" fill="#eef2f6" stroke="#718299" stroke-width="2"/>
  ${heat ? `<image width="300" height="500" preserveAspectRatio="none" href="${raster()}"/>` : ''}
  ${
    !thermal()
      ? `<path d="${f.outline}" stroke="${heat ? '#fff' : blue}" stroke-width="3" fill="${heat ? 'none' : '#dfeaff'}" stroke-dasharray="${heat ? '10 6' : ''}"/>
  ${heat || legs ? '' : `<path d="${f.block}" fill="#3576cf"/>${line(-9, axis, 309, axis, amber, '10 5', 3)}`}
  <rect x="24" y="24" width="252" height="452" rx="14" fill="none" stroke="${heat ? '#b9d8ff' : '#637892'}" stroke-width="3"/>
  ${f.bars.map((b) => dot(b.x, 500 - b.y, heat ? '#fff' : ink, 10)).join('')}`
      : ''
  }
  ${
    legs
      ? frame()
          .shear[d].legs.map(
            (l, i) =>
              dot(l.p_x_m * 1000, 500 - l.p_y_m * 1000, amber, 11) +
              text(i ? 229 : 41, 500 - l.p_y_m * 1000 + 6, 'P' + (i + 1), 22, amber),
          )
          .join('')
      : ''
  }
  <path d="M-12 0V512H312V0" fill="none" stroke="#dc651d" stroke-width="5"/>`
  return `<div class="diagram">${svg(
    214,
    compact ? 204 : 300,
    `<g transform="translate(${compact ? 54 : 37},8) scale(${compact ? 0.33 : 0.46})">${body}</g>
  ${line(compact ? 54 : 37, compact ? 186 : 253, compact ? 153 : 175, compact ? 186 : 253)}
  ${text(105, compact ? 201 : 270, '300 mm', 12, gray, 'middle')}
  <g transform="translate(${compact ? 175 : 198} ${compact ? 95 : 125}) rotate(-90)">${text(0, 0, '500 mm', 12, gray, 'middle')}</g>
  ${!compact ? text(107, 294, heat ? L('Campo térmico', 'Thermal field') : legs ? L('Puntos de control', 'Control points') : L('Sección reducida', 'Reduced section'), 12, ink, 'middle') : ''}`,
    L('Sección de la viga', 'Beam section'),
  )}</div>`
}
function chart(title, series, unit, max) {
  const x = (i) => 36 + i * 5.1,
    y = (v) => 144 - (v / max) * 116
  const grid = Array.from(
    { length: 5 },
    (_, i) =>
      line(36, 28 + i * 29, 342, 28 + i * 29, '#dfe6ef') +
      text(29, 32 + i * 29, fmt((max * (4 - i)) / 4, 0), 11, gray, 'end') +
      text(x(i * 15), 162, i * 15, 11, gray, 'middle'),
  ).join('')
  const curves = series
    .map(([label, c, values, dash]) => {
      let connected = false
      const path = values
        .map((v, i) => {
          if (v == null) {
            connected = false
            return ''
          }
          const s = (connected ? 'L' : 'M') + x(i) + ' ' + y(Math.abs(v))
          connected = true
          return s
        })
        .join(' ')
      return (
        `<path d="${path}" stroke="${c}" stroke-width="2.4" stroke-dasharray="${dash || ''}" fill="none"/>` +
        (values[S.t] != null ? dot(x(S.t), y(Math.abs(values[S.t])), c, 4) : '')
      )
    })
    .join('')
  return `<div class="chart"><h4>${title} · ${unit}</h4>${svg(362, 170, grid + line(x(S.t), 20, x(S.t), 144, ink, '3 3') + curves + text(x(S.t), 14, S.t + ' min', 11, ink, 'middle'), title)}
  <div class="legend">${series.map(([l, c, , dash]) => `<span><i style="border-color:${c};border-top-style:${dash ? 'dashed' : 'solid'}"></i>${l}</span>`).join('')}</div></div>`
}
function thermalPlot() {
  const series = [
    [L('Incendio', 'Fire'), amber, frames.map((_, i) => gas(i))],
    ['P1', blue, frames.map((f) => f.heat[10 * 31 + 15])],
  ]
  if (!thermal()) series.push([L('Barra 1', 'Bar 1'), teal, frames.map((f) => f.flex[0].bars[0].t)])
  return chart(L('Temperatura', 'Temperature'), series, '°C', 1000)
}
function plots() {
  if (thermal()) return `<div class="technical">${section()}${thermalPlot()}</div>`
  const bending = dirs().flatMap((d) =>
    [0, 2].map((j) => [
      (j ? L('Zonas', 'Zones') : '500 °C') + (d ? ' −' : ' +'),
      [blue, '#794db6', teal, '#996827'][d + j],
      frames.map((f) => f.flex[d + j].m),
      j ? '7 4' : '',
    ]),
  )
  const shear = [
    [
      L('Resistencia', 'Resistance'),
      teal,
      checks[caseId()].v.map((v, i) => (S.mode === 4 && i >= 38 && i <= 47 ? null : v)),
    ],
  ]
  if (moment()) bending.push([L('Acción', 'Demand'), amber, frames.map(() => 60), '5 3'])
  if (demand()) shear.push([L('Acción', 'Demand'), amber, frames.map(() => 35), '5 3'])
  return `<div class="plotgrid">${chart(L('Flexión · |M|', 'Bending · |M|'), bending, 'kN·m', 160)}${chart(L('Cortante', 'Shear'), shear, 'kN', 160)}</div>`
}
function facts() {
  const c = checks[caseId()]
  const failure = (f) => (f?.status === 'survived' ? '> 60 min' : fmt(f.minute) + ' min')
  const list = thermal()
    ? [
        [L('Gas', 'Gas'), fmt(gas(S.t), 1) + ' °C'],
        [L('Sección · máx.', 'Section max.'), fmt(Math.max(...frame().heat), 0) + ' °C'],
        [L('Duración', 'Duration'), '60 min'],
      ]
    : !demand()
      ? [
          [L('Barras', 'Bars'), '5'],
          [L('Ramas', 'Legs'), '2'],
          [L('Duración', 'Duration'), '60 min'],
        ]
      : [
          [
            L('Clase · flexión B.1', 'Class · bending B.1'),
            c.flex.class_r_min ? 'R' + c.flex.class_r_min : '—',
          ],
          [L('Fallo a flexión B.1', 'Bending failure B.1'), moment() ? failure(c.flex.failure) : '—'],
          [L('Fallo a cortante', 'Shear failure'), S.mode === 4 ? '—' : failure(c.shear)],
        ]
  return `<div class="facts">${list.map(([l, v]) => `<div><small>${l}</small><b>${v}</b></div>`).join('')}</div>`
}
const missing = () => S.mode === 4 && S.t >= 38 && S.t <= 47
const util = (a, v) =>
  `<span class="meter"><i style="width:${Math.min(100, 100 * Math.abs(a / v))}%;background:${Math.abs(a / v) > 1 ? amber : teal}"></i></span>${fmt(100 * Math.abs(a / v))} %`
function results() {
  if (thermal())
    return table(
      [L('Punto', 'Point'), L('Posición', 'Position'), L('Temperatura', 'Temperature')],
      [['P1', '150 × 100 mm', fmt(frame().heat[325], 0) + ' °C']],
    )
  const rows = []
  for (const d of dirs())
    for (const j of [0, 2]) {
      const a = moment() && d === +negative() ? (d ? -60 : 60) : null
      rows.push([
        j / 2,
        methods()[j / 2] + (dirs().length === 2 ? (d ? ' (−)' : ' (+)') : ''),
        a,
        frame().flex[d + j].m,
        'kN·m',
        d,
      ])
    }
  rows.push([
    2,
    methods()[2],
    demand() ? 35 : null,
    missing() ? null : checks[caseId()].v[S.t],
    'kN',
    caseId() === 1 ? 1 : 0,
  ])
  return `<div class="scroll"><table><thead><tr>${[L('Comprobación', 'Check'), L('Acción', 'Demand'), L('Resistencia', 'Resistance'), L('Uso E/R', 'Ratio E/R')].map((h) => '<th>' + h + '</th>').join('')}</tr></thead><tbody>${rows.map(([id, label, a, v, u, d]) => `<tr ${S.variant === 3 ? `class="inspect ${S.focus === id && (id === 2 || d === S.dir) ? 'active' : ''}" tabindex="0" onclick="focusRow(${id},${d})" onkeydown="if(event.key==='Enter')this.click()"` : ''}><td>${label}</td><td>${a === null ? '—' : fmt(a) + ' ' + u}</td><td><b>${v === null ? '—' : fmt(v) + ' ' + u}</b></td><td>${a === null || v === null ? '—' : util(a, v)}</td></tr>`).join('')}</tbody></table></div>`
}
function summary() {
  const [project, element, author] = S.identity.map(esc)
  const note = thermal()
    ? L('Hormigón de árido silíceo · Tres caras expuestas', 'Siliceous concrete · Three exposed faces')
    : 'C30/37 · B500 · 3Ø16 + 2Ø12'
  const states = [
    '',
    L(
      'Sin acciones. Se muestran las capacidades resistentes en ambos sentidos.',
      'No actions. Both bending capacities are shown.',
    ),
    L(
      'Proyecto sin armaduras. Solo se incluye el análisis térmico.',
      'No reinforcement. Thermal analysis only.',
    ),
    L(
      'Comprobación mecánica bloqueada. Separación insuficiente en la fila inferior.',
      'Mechanical check blocked. Insufficient spacing in the bottom row.',
    ),
    L(
      'Ejemplo simulado. No se pudo obtener el equilibrio de cortante entre 38 y 47 min. Tiempo de fallo indeterminado.',
      'Simulated gap. Shear equilibrium unavailable from 38 to 47 min. Failure time unknown.',
    ),
    L(
      'Momento nulo. Se comparan ambas capacidades y gobierna el menor cortante.',
      'Zero moment. Both bending capacities and the lower shear resistance are shown.',
    ),
    L(
      'La acción supera la resistencia a flexión desde el minuto 0.',
      'Bending demand exceeds capacity from minute 0.',
    ),
  ]
  const context = `<div class="scope"><h2>${L('Datos de partida', 'Input data')}</h2>
  ${table(
    [L('Parámetro', 'Parameter'), L('Valor', 'Value')],
    [
      [L('Incendio y duración', 'Fire and duration'), 'ISO 834 · 60 min'],
      [L('Caras expuestas', 'Exposed faces'), L('Inferior y dos laterales', 'Bottom and both sides')],
      [L('Temperatura del gas', 'Gas temperature') + ' · ' + S.t + ' min', fmt(gas(S.t), 1) + ' °C'],
      ...(thermal()
        ? []
        : [
            [L('Armadura inferior / superior', 'Bottom / top reinforcement'), '3Ø16 / 2Ø12 · a = 40 mm'],
            [L('Estribos', 'Stirrups'), 'Ø8 / 150 · θ = 45°'],
          ]),
    ],
  )}</div>`
  return `<div class="hero"><div><div class="eyebrow">${L('Resumen ejecutivo', 'Executive summary')} · ${S.t} min</div>
  <h1>${thermal() ? L('Análisis térmico', 'Thermal analysis') : L('Resistencia al fuego', 'Fire resistance')}${element ? ' · ' + element : ''}</h1>
  <p class="by">${[project, author].filter(Boolean).join(' · ')}</p>
  <p class="by">${L('Viga', 'Beam')} 300 × 500 mm · ${note} · ISO 834</p>${facts()}</div>
  ${section('heat', 0, true)}</div>
  ${states[S.mode] ? warning(states[S.mode], [3, 4, 6].includes(S.mode) ? 'problem' : 'info') : ''}
  <div class="spread"><h2>${L(thermal() ? 'Seguimiento térmico' : 'Comprobaciones', thermal() ? 'Thermal monitoring' : 'Checks')} · ${S.t} min</h2></div>
  ${results()}
  ${!thermal() ? `<p class="small">${L('B.2 se incluye como comparación numérica. La clase R corresponde solo a flexión por B.1.', 'B.2 is a numerical comparison. R classification applies only to B.1 bending.')}</p>` : ''}
  ${warning(`<b>${L('Uso didáctico. Sin certificación.', 'Educational use. Not certified.')}</b> ${L('Revisar el riesgo de desprendimiento del hormigón.', 'Review the risk of concrete spalling.')} ${thermal() ? '' : L('Se supone anclaje suficiente. Revisar las esquinas en el método de zonas.', 'Adequate anchorage assumed. Review corners in the zone method.')}`)}${context}`
}
function inspector() {
  const i = S.focus,
    d = S.dir,
    f = frame().flex[i === 1 ? 2 + d : d]
  const sd = caseId() === 2 ? +(frame().shear[1].v < frame().shear[0].v) : +negative()
  const sh = frame().shear[sd]
  return `<div class="panel"><div class="group"><div class="eyebrow">Detalle · ${S.t} min</div>
  ${thermal() ? '<h3>Campo térmico</h3>' : `<select aria-label="Comprobación" onchange="focusRow(+this.value)">${['Isoterma de 500 °C', 'Método de zonas', 'Cortante'].map((m, j) => `<option value="${j}" ${i === j ? 'selected' : ''}>${m}</option>`).join('')}</select>`}
  ${thermal() ? section() : i === 2 && missing() ? warning('Sin equilibrio', 'problem') : section(i === 2 ? 'legs' : 'flex', i === 2 ? sd : i === 1 ? d + 2 : d)}
  </div><div class="group">
  ${thermal() ? '' : pair('Flexión', (i === 2 ? sd : d) ? 'Negativa' : 'Positiva')}
  ${thermal() ? pair('ISO 834', fmt(gas(S.t), 1) + ' °C') : i === 2 ? (missing() ? '—' : pair('Brazo z', mm(sh.z)) + pair('Ángulo θ', '45°') + pair('V<sub>Rd,fi</sub>', fmt(sh.v) + ' kN')) : pair('Eje neutro x', mm(f.neutral)) + pair('Bloque λx', mm(f.depth)) + pair('Fuerza C', fmt(f.fc) + ' kN') + pair('M<sub>Rd,fi</sub>', fmt(f.m) + ' kN·m')}
  ${btn('Ver anexo ' + (thermal() ? 'A' : i === 2 ? 'E' : 'D') + icon('arrow'), `goEvidence(${thermal() ? 0 : i === 2 ? 4 : 3})`, 'primary')}
  </div></div>`
}
function goEvidence(i) {
  S.annex[i] = 1
  render()
  jump(key(i))
  if (i === 3)
    document.querySelectorAll('article[id^=D]')[dirs().indexOf(S.dir) * 2 + S.focus]?.scrollIntoView()
}
function thermalModel() {
  return `<div class="technical">${section()}<div>
  <h3>${L('Sección y exposición', 'Section and exposure')}</h3>
  <p>${L('Fuego en la cara inferior y en ambos laterales. La cara superior permanece expuesta al ambiente.', 'Bottom and both sides exposed to fire. The upper face is exposed to ambient air.')}</p>
  ${table(
    [L('Parámetro', 'Parameter'), L('Valor', 'Value')],
    [
      [L('Malla T3', 'T3 mesh'), '10 × 10 mm'],
      [L('Nodos', 'Nodes'), '1 581'],
      ['Δt', '30 s'],
      [L('Humedad', 'Moisture'), fmt(1.5, 1) + ' %'],
      ['ρ₂₀', '2 300 kg/m³'],
      ['hᶠ / hᵃ', '25 / 4 W/(m²·K)'],
      ['ε', fmt(0.7, 1)],
    ],
  )}
  </div></div>
  <p>${L('Temperatura inicial y ambiente de 20 °C. Conductividad inferior EC2. El modelo térmico no incluye el efecto de las barras ni el desprendimiento del hormigón.', 'Initial and ambient temperature of 20 °C. EC2 lower conductivity limit. Steel bars and spalling are omitted from the thermal model.')}</p>
  <div class="legend"><span>20 °C</span><span style="height:9px;flex:1;background:linear-gradient(90deg,#162b5b,#27599e,#31aac2,#9bd5bf,#f6de7f,#f89231,#d34221,#911730)"></span><span>1 000 °C</span></div>
  ${thermalPlot()}<small>P1 · 150 × 100 mm ${thermal() ? '' : ' · ' + L('Barra 1', 'Bar 1') + ' · 40 × 40 mm'}</small>`
}
function validation() {
  return `<p>${L('Temperaturas contrastadas con perfiles digitalizados de EN 1992-1-2:2004, anexo A. Cada punto debe satisfacer el criterio de Calcina.', 'Temperatures compared with digitised profiles from EN 1992-1-2:2004, Annex A. Every point must meet Calcina’s acceptance criterion.')}</p>
  <div class="formula">| T − T<sub>ref</sub> | ≤ max (${fmt(0.05)} T<sub>ref</sub>, 25 °C)</div>
  ${table(
    L(
      ['Caso', 'Puntos', 'Error máx.', 'Tope de regresión'],
      ['Benchmark', 'Points', 'Max. error', 'Regression bound'],
    ),
    [
      [L('Losa', 'Slab') + ' · 200 mm', '54', fmt(9.7, 1) + ' °C', '< ' + fmt(12.5, 1) + ' °C'],
      [L('Viga', 'Beam') + ' · 300 × 600 mm', '49', fmt(23.8, 1) + ' °C', '< 30 °C'],
    ],
  )}
  ${warning(L('Estos ensayos validan el solver en casos de referencia. El proyecto actual tiene una sección y una malla propias.', 'These tests validate the solver for reference cases. This project has its own section and mesh.'), 'info')}
  <h2>${L('Alcance y referencias', 'Scope and references')}</h2><p>${L('Losa con una cara expuesta, R30–R240. Viga con tres caras expuestas, R60–R120. Fuego normalizado ISO 834.', 'One-sided slab, R30–R240. Three-sided beam, R60–R120. Standard ISO 834 fire.')}</p>
  <p>EN 1992-1-2:2004 · A.2, A.7, A.8 · §3.3<br>EN 1991-1-2 · §3.1<br><a href="../validation/ec2_annex_a/README.md">Calcina · ${L('Datos y protocolo de validación', 'Data and validation protocol')}</a></p>`
}
function barsTable(f) {
  return table(
    [L('Barra', 'Bar'), 'T · °C', 'kₛ', 'ε · ‰', 'σ · MPa', 'F · kN'],
    f.bars.map((b, i) => [i + 1, fmt(b.t, 1), fmt(b.ks.value, 4), fmt(b.e, 3), fmt(b.stress), fmt(b.force)]),
  )
}
const sign = (d) => (d % 2 ? L('Negativa', 'Hogging') : L('Positiva', 'Sagging'))
const shearDirs = () => (moment() ? [+negative()] : [0, 1])
function temperatures() {
  return `<h2>${L('Armadura longitudinal', 'Longitudinal reinforcement')}</h2>
  ${table(
    [L('Barra', 'Bar'), 'Ø · mm', 'x · mm', 'y · mm', 'T · °C'],
    frame().flex[0].bars.map((b, i) => [i + 1, i < 3 ? 16 : 12, fmt(b.x, 1), fmt(b.y, 1), fmt(b.t, 1)]),
  )}
  <h2>${L('Ramas del estribo', 'Stirrup legs')} · Ø8 / 150</h2>
  ${
    missing()
      ? warning(
          L(
            'Puntos P no disponibles por falta de equilibrio.',
            'P points unavailable due to unresolved equilibrium.',
          ),
          'problem',
        )
      : table(
          [L('Sentido', 'Direction'), 'P', 'x · mm', 'y · mm', 'T · °C'],
          shearDirs().flatMap((d) =>
            frame().shear[d].legs.map((l) => [
              sign(d),
              l.leg,
              fmt(l.p_x_m * 1000, 1),
              fmt(l.p_y_m * 1000, 1),
              fmt(l.temperature_c, 1),
            ]),
          ),
        )
  }`
}
function diagram(d) {
  const f = frame().flex[d],
    y = (val) => 8 + (500 - val) * 0.46,
    neutral = f.y + (d % 2 ? 1 : -1) * f.neutral
  let body = line(0, y(neutral), 470, y(neutral), amber, '4 4')
  const labels = L(['Deformación', 'Tensión', 'Fuerza'], ['Strain', 'Stress', 'Force'])
  const xs = [65, 220, 376]
  xs.forEach((x, i) => (body += text(x, 268, labels[i], 14, ink, 'middle') + line(x, 8, x, 238)))
  const strain = (v) => 65 + (54 * v) / Math.max(3.5, ...f.bars.map((b) => Math.abs(b.e)))
  const extreme = d % 2 ? Math.max(...f.bars.map((b) => b.y)) : Math.min(...f.bars.map((b) => b.y))
  body += line(strain(3.5), y(f.y), strain(f.bars.find((b) => b.y === extreme).e), y(extreme), blue, '', 2)
  body += `<rect x="220" y="${y(f.y) - (d % 2 ? f.depth * 0.46 : 0)}" height="${f.depth * 0.46}" width="46" fill="#6ba2ed"/>`
  for (const b of f.bars)
    body +=
      dot(strain(b.e), y(b.y), blue) +
      line(220, y(b.y), 220 + b.stress * 0.11, y(b.y), blue, '', 2) +
      dot(220 + b.stress * 0.11, y(b.y), blue)
  for (const b of [
    { y: f.cy, force: f.fc },
    ...Array.from(new Set(f.bars.map((b) => b.y))).map((v) => ({
      y: v,
      force: f.bars.filter((b) => b.y === v).reduce((a, b) => a + b.force, 0),
    })),
  ]) {
    const x = 376 + Math.sign(b.force) * (12 + Math.abs(b.force) * 0.13),
      u = y(b.y),
      c = b.force < 0 ? amber : teal
    body +=
      line(376, u, x, u, c, '', 2) + `<path d="M${x} ${u}l${-Math.sign(b.force) * 6} -4v8Z" fill="${c}"/>`
  }
  return `<div class="diagram">${svg(470, 300, body + text(65, 288, 'ε · ‰', 12, gray, 'middle') + text(220, 288, 'σ · MPa', 12, gray, 'middle') + text(376, 288, 'ΣF · kN', 12, gray, 'middle'))}</div>`
}
function flexure(d) {
  const f = frame().flex[d]
  return `<h2>${methods()[d >> 1]} · ${sign(d)}</h2>
  <div class="technical bending">${section('flex', d)}${diagram(d)}</div>
  <p class="small">${L('Trazo naranja discontinuo · eje neutro. Azul oscuro · bloque comprimido. Diagramas esquemáticos con escala horizontal independiente.', 'Dashed orange line · neutral axis. Dark blue · compression block. Schematic diagrams with independent horizontal scales.')}</p>
  ${table(
    [L('Magnitud', 'Quantity'), L('Valor', 'Value')],
    [
      [L('Área retenida', 'Retained area'), fmt(f.area) + ' mm²'],
      [L('Eje neutro x', 'Neutral axis x'), mm(f.neutral)],
      ['λx', mm(f.depth)],
      ['C', fmt(f.fc) + ' kN'],
      [
        L('Brazo de C respecto a la fibra comprimida', 'C lever arm from compression face'),
        mm(Math.abs(f.cy - f.y)),
      ],
      ['M<sub>Rd,fi</sub>', fmt(f.m) + ' kN·m'],
    ],
  )}
  ${d >= 2 ? warning(L('Revisar esquinas. Retranqueos por cara expuesta', 'Check corners. Setbacks per exposed edge') + ' · ' + f.offsets.map(mm).join(' / ')) : ''}`
}
function shear(d) {
  if (missing())
    return warning(
      L(
        'Sin equilibrio. No se asigna resistencia a este minuto.',
        'Unresolved equilibrium. No resistance assigned for this minute.',
      ),
      'problem',
    )
  const s = frame().shear[d]
  let body = ''
  for (let i = 0; i < 5; i++) {
    const x = 20 + i * 78
    body += line(x, 48, x, 126, amber, '', 3)
    if (i < 4) body += line(x, 126, x + 78, 48, '#6299dc', '', 10)
  }
  body += line(20, 48, 332, 48, ink, '', 5) + line(20, 126, 332, 126, ink, '', 5)
  body +=
    line(352, 48, 352, 126) +
    line(346, 48, 358, 48) +
    line(346, 126, 358, 126) +
    text(359, 89, 'z') +
    text(52, 115, '45°') +
    text(20, 26, L('Bielas comprimidas', 'Compression struts'), 13, blue) +
    text(20, 155, L('Tirantes verticales', 'Vertical ties'), 13, amber)
  return `<h2>${sign(d)} · EN 1992-1-2 · D.3</h2><div class="technical">${section('legs', d)}
  <div class="diagram">${svg(380, 170, body)}<small>${L('Celosía conceptual · sin escala longitudinal', 'Conceptual truss · longitudinal view not to scale')}</small></div></div>
  <h2>${L('Magnitudes calculadas', 'Calculated values')}</h2>
  ${table(
    [L('Parámetro', 'Parameter'), L('Valor', 'Value')],
    [
      ['θ', '45°'],
      ['z', mm(s.z)],
      ['V<sub>Rd,s</sub>', fmt(s.legs.reduce((a, l) => a + l.v, 0)) + ' kN'],
      ['V<sub>Rd,max</sub>', fmt(s.limit) + ' kN'],
      ['V<sub>Rd,fi</sub>', fmt(s.v) + ' kN'],
    ],
  )}
  ${warning(L('La comprobación supone anclaje suficiente de la armadura traccionada.', 'Adequate anchorage of the tension steel is assumed.'))}`
}
function detail(i, d) {
  const f = frame().flex[i === 1 ? 2 + d : d],
    b = f.bars[3],
    s = frame().shear[d]
  const title = `<h2>${methods()[i]} · ${sign(d)}</h2>`
  if (i === 2) {
    if (missing()) return title + shear(d)
    return (
      title +
      `<p>${L('Cada rama aporta resistencia según la temperatura en P. La biela limita la suma.', 'Each leg contributes according to its temperature at P. The strut limits their sum.')}</p>
    <div class="formula">V<sub>Rd,fi</sub> = min ( Σ V<sub>i</sub>, V<sub>Rd,max</sub> )<br>
    min ( ${s.legs.map((l) => fmt(l.v, 3)).join(' + ')} , ${fmt(s.limit, 3)} )<b>${fmt(s.v)} kN</b></div>
    ${table(
      ['P', 'T · °C', 'kₛ', 'A · mm²', 'V · kN'],
      s.legs.map((l) => [l.leg, fmt(l.temperature_c, 1), fmt(l.k_s, 4), fmt(l.area_m2 * 1e6), fmt(l.v)]),
    )}
    <p>EN 1992-1-2 · D.3 / EN 1992-1-1 · §6.2.3</p>`
    )
  }
  const [a, z] = b.ks.temperatures_c,
    [l, h] = b.ks.factors
  return (
    title +
    `<p>${L('Barra 4 · La temperatura reduce la resistencia del acero. Se interpola entre las dos temperaturas tabuladas.', 'Bar 4 · Temperature reduces steel strength. Interpolate between the two tabulated temperatures.')}</p>
  <div class="formula">k<sub>s,θ</sub> = k₁ + (θ − θ₁) (k₂ − k₁) / (θ₂ − θ₁)<br>
  ${fmt(l)} + (${fmt(b.t, 3)} − ${a}) × (${fmt(h)} − ${fmt(l)}) / (${z} − ${a})
  <b>k<sub>s,θ</sub> = ${fmt(b.ks.value, 4)}</b></div>
  <small>EN 1992-1-2:2004 · Fig. 4.2a</small>
  <h2>${L('Fuerzas longitudinales', 'Longitudinal forces')}</h2>
  <p>${L('La fuerza se obtiene multiplicando la tensión por el área de la barra.', 'Multiply steel stress by the bar area to obtain the force.')}</p>
  <div class="formula">F₄ = σ₄ A₄ = ${fmt(b.stress, 3)} × ${fmt(b.area, 3)} / 1 000 = ${fmt(b.force)} kN</div>
  ${barsTable(f)}<p>EN 1992-1-1 · §6.1 · ${f.iterations} ${L('bisecciones', 'bisections')} · M<sub>Rd,fi</sub> = ${fmt(f.m)} kN·m</p>`
  )
}
function documentView() {
  const evolution = L('Evolución', 'History')
  const [a, b, c, d, e, f] = names()
  const caption = L(
    'La línea vertical marca el minuto seleccionado. Las curvas muestran la simulación completa.',
    'The vertical line marks the selected minute. Curves cover the full simulation.',
  )
  const notes = esc(S.identity[3]).replaceAll('\n', '<br>')
  pages = [
    ['summary', L('Resumen', 'Summary'), summary()],
    [
      'history',
      evolution,
      `<div class="spread"><h2>${evolution} · 0–60 min</h2><small>${L('Corte', 'Selected')} · ${S.t} min</small></div><p class="scope">${caption}</p>${plots()}${notes ? '<h2>' + L('Observaciones', 'Notes') + '</h2><p>' + notes + '</p>' : ''}`,
    ],
  ]
  if (enabled(0)) pages.push(['A', a, thermalModel()])
  if (enabled(1)) pages.push(['B', b, validation()])
  if (enabled(2)) pages.push(['C', c, temperatures()])
  if (enabled(3)) for (const dir of dirs()) for (const k of [0, 2]) pages.push(['D', d, flexure(k + dir)])
  if (enabled(4)) for (const dir of shearDirs()) pages.push(['E', e, shear(dir)])
  if (enabled(5))
    S.methods.forEach((on, i) => {
      if (on) for (const dir of i === 2 ? shearDirs() : dirs()) pages.push(['F', f, detail(i, dir)])
    })
  const seen = new Set()
  const date = new Date().toLocaleDateString(S.en ? 'en-GB' : 'es-ES')
  $('paper').lang = S.en ? 'en' : 'es'
  $('paper').innerHTML = pages
    .map(([id, title, body], n) => {
      const anchor = seen.has(id) ? id + n : id
      seen.add(id)
      return `<article class="sheet" id="${anchor}">
      <div class="folio"><b>${icon('doc')}CALCINA · ${id.length === 1 ? L('ANEXO ', 'APPENDIX ') + id : L('MEMORIA DE CÁLCULO', 'CALCULATION REPORT')}</b><span>EN 1992-1-2:2004 · ${date}</span><span class="printmark">MOCKUP</span></div>
      ${id.length === 1 ? `<div class="eyebrow">${L('Anexo', 'Appendix')} ${id} · ${S.t} min</div><h1>${title}</h1>` : ''}
      ${body}<footer class="spread"><span>Calcina v0.2.1 · ${L('Uso didáctico · Sin certificación', 'Educational use · Not certified')}</span><span>${n + 1} / ${pages.length}</span></footer>
    </article>`
    })
    .join('')
  pageCount = pages.length
  pagesById = Object.fromEntries(pages.map(([id], i) => [id, i + 1]).reverse())
  pages = pages.filter(([id], i, list) => list.findIndex((p) => p[0] === id) === i)
  if (!seen.has(S.current)) S.current = 'summary'
}
let pageCount, pagesById
async function start() {
  const bytes = Uint8Array.from(atob(payload), (c) => c.charCodeAt(0))
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))
  ;({ frames, checks } = await new Response(stream).json())
  render()
  new ResizeObserver(([entry]) => {
    entry.target.style.setProperty('--scale', Math.min(1, entry.contentRect.width / 794))
  }).observe($('paper'))
}
window.addEventListener('hashchange', () => {
  const id = Number(location.hash[2]) || 1
  if (id !== S.variant && [1, 2, 3].includes(id) && frames) {
    S.variant = id
    render()
  }
})
start().catch((e) => {
  $('paper').textContent = 'No se pudieron leer los datos del ejemplo. ' + e.message
})
