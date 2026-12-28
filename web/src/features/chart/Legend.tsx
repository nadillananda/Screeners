import { useEffect, useState } from 'react'
import { icons } from '../../components/icons'
import { formatPrice, formatVolume, pairLabel } from '../../lib/format'
import styles from './Chart.module.css'
import type { ChartController, LegendData } from './chartController'
import { INDICATORS } from './indicators/registry'
import { COMPARE_COLORS, useChartStore } from './store'

interface Props {
  ctrl: ChartController | null
  /** The pair's price decimals, when known. */
  decimals: number | null
  title: string
  onEdit: (id: string) => void
}

/** OHLC and indicator values for the bar under the crosshair (or the latest). */
export function Legend({ ctrl, decimals, title, onEdit }: Props) {
  const [data, setData] = useState<LegendData | null>(null)
  const indicators = useChartStore((s) => s.indicators)
  const updateIndicator = useChartStore((s) => s.updateIndicator)
  const removeIndicator = useChartStore((s) => s.removeIndicator)
  const compares = useChartStore((s) => s.compares)
  const removeCompare = useChartStore((s) => s.removeCompare)

  useEffect(() => {
    if (!ctrl) return
    let frame = 0
    let pending: LegendData | null = null
    ctrl.onLegend((d) => {
      pending = d
      if (!frame) {
        frame = requestAnimationFrame(() => {
          frame = 0
          setData(pending)
        })
      }
    })
    return () => cancelAnimationFrame(frame)
  }, [ctrl])

  const bar = data?.bar
  const prev = data?.previousClose
  const change = bar && prev ? bar.close - prev : null
  const changePct = change != null && prev ? (change / prev) * 100 : null
  const tone = change == null ? '' : change >= 0 ? styles.up : styles.down

  return (
    <div className={styles.legend}>
      <div className={styles.legendRow}>
        <strong>{title}</strong>
        {bar && (
          <span className={styles.ohlc}>
            <span>
              O <b className={tone}>{formatPrice(bar.open, decimals)}</b>
            </span>
            <span>
              H <b className={tone}>{formatPrice(bar.high, decimals)}</b>
            </span>
            <span>
              L <b className={tone}>{formatPrice(bar.low, decimals)}</b>
            </span>
            <span>
              C <b className={tone}>{formatPrice(bar.close, decimals)}</b>
            </span>
            {change != null && changePct != null && (
              <b className={tone}>
                {change >= 0 ? '+' : ''}
                {formatPrice(change, decimals)} ({change >= 0 ? '+' : ''}
                {changePct.toFixed(2)}%)
              </b>
            )}
            <span>
              Vol <b>{formatVolume(bar.volume)}</b>
            </span>
          </span>
        )}
      </div>
      {compares.map((id, i) => {
        const value = data?.compares.get(id)
        return (
          <div key={id} className={styles.legendRow}>
            <span
              className={styles.legendName}
              style={{ color: COMPARE_COLORS[i % COMPARE_COLORS.length] }}
            >
              {pairLabel(id)}
            </span>
            <span className={styles.legendValues}>
              <span>{value == null ? '–' : formatPrice(value)}</span>
            </span>
            <span className={styles.legendActions}>
              <button
                type="button"
                aria-label={`Stop comparing ${pairLabel(id)}`}
                title="Stop comparing"
                onClick={() => removeCompare(id)}
              >
                {icons.close}
              </button>
            </span>
          </div>
        )
      })}
      {indicators.map((inst) => {
        const def = INDICATORS[inst.kind]
        const values = data?.values.get(inst.id) ?? []
        return (
          <div key={inst.id} className={styles.legendRow} data-hidden={!inst.visible}>
            <span className={styles.legendName} style={{ color: inst.color }}>
              {def.label(inst.params)}
            </span>
            <span className={styles.legendValues}>
              {values.map((v, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: outputs have a fixed order
                <span key={i}>
                  {v == null
                    ? '–'
                    : inst.kind === 'volume' || inst.kind === 'obv'
                      ? formatVolume(v)
                      : formatPrice(v)}
                </span>
              ))}
            </span>
            <span className={styles.legendActions}>
              <button
                type="button"
                aria-label={`${inst.visible ? 'Hide' : 'Show'} ${def.name}`}
                title={inst.visible ? 'Hide' : 'Show'}
                onClick={() => updateIndicator(inst.id, { visible: !inst.visible })}
              >
                {inst.visible ? icons.eye : icons.eyeOff}
              </button>
              {def.params.length > 0 && (
                <button
                  type="button"
                  aria-label={`${def.name} settings`}
                  title="Settings"
                  onClick={() => onEdit(inst.id)}
                >
                  {icons.settings}
                </button>
              )}
              <button
                type="button"
                aria-label={`Remove ${def.name}`}
                title="Remove"
                onClick={() => removeIndicator(inst.id)}
              >
                {icons.close}
              </button>
            </span>
          </div>
        )
      })}
    </div>
  )
}
