import { governingSeries, histories, type Mechanical } from './fireHistory'
import { useLang, useT } from './i18n'
import type { Format } from './reportData'
import type { ThermalMetadata } from './types'

type Props = { metadata: ThermalMetadata; fmt: Format }

export function TemperatureBasis() {
  const es = useLang().lang === 'es'
  return (
    <p>
      {es
        ? 'T es la temperatura actual de la barra. T* es la que determina su resistencia. Las temperaturas de las ramas del estribo en P también son las de cálculo. El acero laminado en caliente usa T. El acero trabajado en frío y el GFRP usan los máximos nodales interpolados.'
        : 'T is the current bar temperature. T* governs its strength. Stirrup leg temperatures at P also govern strength. Hot-rolled steel uses T. Cold-worked steel and GFRP use the interpolated nodal maxima.'}
    </p>
  )
}

export function CoolingValidation() {
  return (
    <p className="notice">
      {useLang().lang === 'es'
        ? 'Los perfiles del anexo A de EN 1992-1-2 corresponden al fuego nominal. En la comparación con SAFIR para el incendio de 180 min queda sin resolver una diferencia de 208 °C en la esquina expuesta a los 120 min.'
        : 'The EN 1992-1-2 Annex A profiles cover nominal fire. The SAFIR comparison for the 180 min fire has an unresolved 208 °C discrepancy at the exposed corner at 120 min.'}
    </p>
  )
}

export function FireSummary({
  metadata,
  check,
  minute,
  slab,
  fmt,
}: Props & { check: Mechanical | null; minute: number; slab: boolean }) {
  const es = useLang().lang === 'es'
  const t = useT().results
  const a = metadata.annex_a
  if (!a) return null
  const rows = check ? histories(check) : []
  const lead = governingSeries(rows)
  const f = check && 'times' in check ? check.times.first : lead?.failure
  const limits = check && ('flexure' in check ? check.flexure : check.isotherm500).parametric_limits
  const failed = f && 'minute' in f
  const method = lead?.id === 'shear' ? t.shear : t.flexure
  const verdict = !f
    ? es
      ? 'Sin demanda comprobable'
      : 'No checkable demand'
    : failed
      ? (es ? 'Fallo · ' : 'Failure · ') +
        method +
        ' · ' +
        (f.status === 'failed_heating' ? (es ? 'calentamiento' : 'heating') : es ? 'enfriamiento' : 'cooling')
      : f.status === 'survived'
        ? es
          ? 'Resiste el ciclo completo'
          : 'Survived the full fire'
        : f.status === 'fire_not_completed'
          ? es
            ? 'Incendio no completado'
            : 'Fire not completed'
          : es
            ? 'Resultado indeterminado'
            : 'Indeterminate result'
  const values = lead?.values.map((v) => (v == null ? Infinity : Math.abs(v))) ?? []
  const min = values.indexOf(Math.min(...values))
  const minimum = min >= 0 && !values.includes(Infinity)
  const unit = (lead?.id === 'shear' ? 'kN' : 'kN·m') + (slab ? '/m' : '')
  const recovered =
    failed &&
    lead?.demand != null &&
    lead.values[minute] != null &&
    minute > f.minute &&
    values[minute] > Math.abs(lead.demand)
  return (
    <>
      {check && (
        <p className="cycle-result" data-failed={!!failed}>
          <b>{verdict}</b>
          {f && (
            <strong>
              {failed ? fmt(f.minute, 2) : f.status === 'indeterminate' ? f.first_unknown_min : f.through_min} min
            </strong>
          )}
        </p>
      )}
      <dl className="metrics cycle-metrics">
        <div>
          <dt>
            {es ? 'Pico del gas' : 'Gas peak'} · {fmt(a.peak_min)} min
          </dt>
          <dd>{fmt(a.peak_c)} °C</dd>
        </div>
        <div>
          <dt>{es ? 'Gas a 20 °C' : 'Gas at 20 °C'}</dt>
          <dd>{fmt(a.cooling_end_min)} min</dd>
        </div>
        {minimum ? (
          <div>
            <dt>
              {method} · {es ? 'mínimo' : 'minimum'} · {min} min
            </dt>
            <dd>
              {fmt(values[min], 3)} {unit}
            </dd>
          </div>
        ) : (
          <div>
            <dt>Gas · {minute} min</dt>
            <dd>{fmt(metadata.gas_c[minute])} °C</dd>
          </div>
        )}
      </dl>
      {a.cooling_end_min > metadata.gas_c.length - 1 && (
        <p>
          {es
            ? 'Los hitos del gas posteriores al cálculo son valores analíticos.'
            : 'Gas events beyond the simulated interval are analytical predictions.'}
        </p>
      )}
      {recovered && (
        <p>
          {es
            ? 'La recuperación de resistencia no anula el primer fallo.'
            : 'Recovery of capacity does not reverse the first failure.'}
        </p>
      )}
      {f?.status === 'fire_not_completed' && (
        <p>
          {es
            ? 'Amplía la duración. El gas debe volver a 20 °C tras el pico y todos los nodos deben bajar de 25 °C.'
            : 'Extend the duration. Gas must return to 20 °C after the peak and all nodes must fall below 25 °C.'}
        </p>
      )}
      {limits?.numerical_only && (
        <p className="notice">
          {es ? 'Solo resultado numérico' : 'Numerical result only'} · EN 1992-1-2 B.1(b)
          {!limits.opening_ok && ' · O < ' + fmt(0.14) + ' m½'}
          {limits.minimum_width_m == null
            ? ' · qₜ,ᵈ > 800 MJ/m²'
            : ' · b min = ' + fmt(limits.minimum_width_m * 1000, 0) + ' mm'}
        </p>
      )}
      {check && (
        <p>
          {es
            ? 'No se modela la pérdida adicional de resistencia del hormigón al enfriarse. No proceden la clase R ni el método de zonas (EN 1992-1-2 §4.2.1).'
            : 'Additional concrete strength loss during cooling is omitted. R ratings and the zone method do not apply (EN 1992-1-2 §4.2.1).'}
        </p>
      )}
    </>
  )
}

export function FireTrace({ metadata, fmt }: Props) {
  const es = useLang().lang === 'es'
  const a = metadata.annex_a
  if (!a || typeof metadata.fire === 'string') return null
  const p = metadata.fire.parametric
  const growth = es ? { slow: 'Lento', medium: 'Medio', fast: 'Rápido' }[p.growth] : p.growth
  const fuel = a.regime === 'fuel_controlled'
  const entries = [
    ['O', fmt(p.o, 4) + ' m½'],
    ['b', fmt(p.b, 2) + ' J/(m²·s½·K)'],
    ['qₜ,ᵈ', fmt(p.q_td, 2) + ' MJ/m²'],
    [es ? 'Crecimiento' : 'Growth', growth],
    ['Γ', fmt(a.gamma, 6)],
    ['Γ lim', fmt(a.gamma_lim, 6)],
    ['k', fmt(a.k, 6)],
    [es ? 'Γ de calentamiento' : 'Heating Γ', fmt(a.gamma_heating, 6)],
    ['t lim', fmt(a.t_lim_min, 4) + ' min'],
    ['t vent', fmt(a.t_vent_min, 4) + ' min'],
    ['t* max', fmt(a.t_star_max_h, 6) + ' h'],
    [es ? 'Pico del gas' : 'Gas peak', fmt(a.peak_c) + ' °C'],
    [es ? 'Tiempo hasta el pico' : 'Time to peak', fmt(a.peak_min, 6) + ' min'],
    [es ? 'Velocidad de enfriamiento' : 'Cooling rate', fmt(a.cooling_rate_c_per_min, 4) + ' °C/min'],
    [es ? 'Gas a 20 °C' : 'Gas at 20 °C', fmt(a.cooling_end_min, 6) + ' min'],
  ]
  return (
    <>
      <h3>
        EN 1991-1-2 · {es ? 'Anexo A' : 'Annex A'} ·{' '}
        {fuel
          ? es
            ? 'Controlado por combustible'
            : 'Fuel controlled'
          : es
            ? 'Controlado por ventilación'
            : 'Ventilation controlled'}
      </h3>
      <dl className="specs fire-trace">
        {entries.map(([key, value]) => (
          <div key={key}>
            <dt>{key}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p>
        {es ? 'Calentamiento' : 'Heating'} · {a.heating_equations}　{es ? 'Enfriamiento' : 'Cooling'} ·{' '}
        {a.cooling_equations}
      </p>
      <p>
        {es
          ? 'La conductividad y la densidad conservan los valores asociados a la temperatura máxima. El pico de humedad se consume una sola vez. La sección reducida usa los máximos nodales de las muestras de cada minuto. El mapa muestra el campo actual.'
          : 'Conductivity and density retain their values at peak temperature. The moisture peak is consumed once. The reduced section uses nodal maxima from minute samples. The map shows the current field.'}
      </p>
      {a.cooling_end_min > metadata.gas_c.length - 1 && (
        <p className="notice">
          {es
            ? 'El retorno del gas a 20 °C queda fuera del intervalo calculado.'
            : 'The gas returns to 20 °C beyond the simulated interval.'}
        </p>
      )}
    </>
  )
}
