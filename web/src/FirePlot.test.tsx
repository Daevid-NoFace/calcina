import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it, vi } from 'vitest'
import { FirePlot } from './FirePlot'
import type { ThermalMetadata } from './types'

/** Static rendering has no DOM events, so call the handler of the rendered element. */
function press(key: string, minute: number, end = 30.5, ctrlKey = false) {
  const seek = vi.fn()
  const preventDefault = vi.fn()
  const meta = { gas_c: [20] } as unknown as ThermalMetadata
  function Probe() {
    const plot = FirePlot({ meta, end, minute, seek, unit: '°C', label: 'Gas temperature' })
    plot.props.onKeyDown({ key, ctrlKey, preventDefault })
    return plot
  }
  renderToStaticMarkup(<Probe />)
  expect(preventDefault).toHaveBeenCalledTimes(seek.mock.calls.length)
  return seek.mock.calls[0]?.[0]
}

it('seeks whole minutes within the plot from the keyboard', () => {
  expect(press('ArrowLeft', 10)).toBe(9)
  expect(press('ArrowDown', 10)).toBe(9)
  expect(press('ArrowRight', 10)).toBe(11)
  expect(press('ArrowUp', 10)).toBe(11)
  expect(press('Home', 10)).toBe(0)
  expect(press('End', 10)).toBe(30)
  expect(press('ArrowLeft', 0)).toBe(0)
  expect(press('ArrowRight', 30)).toBe(30)
  expect(press('ArrowLeft', 90)).toBe(30)
  expect(press('Enter', 10)).toBeUndefined()
  expect(press('ArrowLeft', 10, 30.5, true)).toBeUndefined()
})

it('exposes the selected minute as a named slider', () => {
  const meta = { gas_c: [20, 100, 200] } as unknown as ThermalMetadata
  const html = renderToStaticMarkup(<FirePlot meta={meta} end={2} minute={1} seek={() => {}} unit="°C" label="Gas temperature" />)
  expect(html).toContain(
    'role="slider" tabindex="0" aria-label="Gas temperature" aria-valuemin="0" aria-valuemax="2" aria-valuenow="1" aria-valuetext="1 min · 100 °C"',
  )
})
