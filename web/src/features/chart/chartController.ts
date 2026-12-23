/**
 * Owns one Lightweight Charts instance: the price series, indicator series
 * and panes, and the drawing layer. React components talk to this class and
 * never to the chart library directly.
 */
import {
  AreaSeries,
  BarSeries,
  CandlestickSeries,
  CrosshairMode,
  createChart,
  HistogramSeries,
  type IChartApi,
  type IPriceLine,
  type ISeriesApi,
  LineSeries,
  LineStyle,
  type Logical,
  type MouseEventParams,
  PriceScaleMode,
  type SeriesType,
  TickMarkType,
  type Time,
  type UTCTimestamp,
} from 'lightweight-charts'
import { DrawingLayer, type LayerTheme } from './drawings/layer'
import { TimeAxis } from './drawings/timeAxis'
import { INDICATORS, type IndicatorInstance, type Output } from './indicators/registry'
import { type Bar, type ChartType, heikinAshi, type ScaleMode } from './types'

export interface ChartTheme extends LayerTheme {
  bg: string
  grid: string
  border: string
  muted: string
}

export interface LegendData {
  bar: Bar | null
  previousClose: number | null
  /** Indicator id -> values for the hovered bar, in output order. */
  values: Map<string, (number | null)[]>
}

interface IndicatorView {
  instance: IndicatorInstance
  series: ISeriesApi<SeriesType>[]
  outputs: Output[]
  guides: IPriceLine[]
}

/** Load older bars when fewer than this many are left of the visible area. */
const PREFETCH_BARS = 40
const VISIBLE_BARS = 140

export class ChartController {
  readonly chart: IChartApi
  readonly layer: DrawingLayer
  private main: ISeriesApi<SeriesType>
  private type: ChartType = 'candles'
  private scaleMode: ScaleMode = 'normal'
  private bars: Bar[] = []
  private step = 3600
  private views = new Map<string, IndicatorView>()
  private instances: IndicatorInstance[] = []
  private legendListener: ((d: LegendData) => void) | null = null
  private olderListener: (() => void) | null = null
  private hoverIndex: number | null = null

  constructor(
    container: HTMLElement,
    private theme: ChartTheme,
  ) {
    this.chart = createChart(container, {
      autoSize: true,
      layout: {
        background: { color: theme.bg },
        textColor: theme.muted,
        fontFamily: 'system-ui, -apple-system, "Segoe UI", sans-serif',
        panes: { separatorColor: theme.border, separatorHoverColor: theme.grid },
      },
      grid: { vertLines: { color: theme.grid }, horzLines: { color: theme.grid } },
      rightPriceScale: { borderColor: theme.border, scaleMargins: { top: 0.08, bottom: 0.08 } },
      timeScale: {
        borderColor: theme.border,
        timeVisible: true,
        secondsVisible: false,
        rightOffset: 8,
        tickMarkFormatter: tickMark,
      },
      crosshair: { mode: CrosshairMode.Normal },
      localization: { timeFormatter: (t: Time) => fullTime(t as UTCTimestamp) },
    })
    this.layer = new DrawingLayer(theme)
    this.main = this.createMain('candles')
    this.chart.subscribeCrosshairMove((p) => this.onCrosshair(p))
    this.chart.timeScale().subscribeVisibleLogicalRangeChange((range) => {
      if (range && range.from < PREFETCH_BARS && this.bars.length > 0) this.olderListener?.()
    })
  }

  get series(): ISeriesApi<SeriesType> {
    return this.main
  }

  get data(): readonly Bar[] {
    return this.bars
  }

  onLegend(fn: (d: LegendData) => void): void {
    this.legendListener = fn
  }

  onNeedOlder(fn: () => void): void {
    this.olderListener = fn
  }

  /** Replaces all data, e.g. after switching symbol or timeframe. */
  setData(bars: Bar[], stepSeconds: number): void {
    this.bars = bars
    this.step = stepSeconds
    this.syncAxis()
    this.applyPriceFormat()
    this.main.setData(this.mainData())
    this.renderIndicators(true)
    const n = bars.length
    this.chart.timeScale().setVisibleLogicalRange({
      from: Math.max(0, n - VISIBLE_BARS) as Logical,
      to: (n + 8) as Logical,
    })
    this.emitLegend()
  }

  /** Adds older bars on the left without moving what the user is looking at. */
  prepend(older: Bar[]): void {
    const first = this.bars[0]?.time ?? Number.POSITIVE_INFINITY
    const fresh = older.filter((b) => b.time < first)
    if (fresh.length === 0) return
    const range = this.chart.timeScale().getVisibleLogicalRange()
    this.bars = [...fresh, ...this.bars]
    this.syncAxis()
    this.main.setData(this.mainData())
    this.renderIndicators(true)
    if (range) {
      this.chart.timeScale().setVisibleLogicalRange({
        from: (range.from + fresh.length) as Logical,
        to: (range.to + fresh.length) as Logical,
      })
    }
  }

  /** Applies a live candle: replaces the last bar or appends a new one. */
  upsert(bar: Bar): void {
    const last = this.bars[this.bars.length - 1]
    if (last && bar.time < last.time) return
    const appended = !last || bar.time > last.time
    if (appended) this.bars.push(bar)
    else this.bars[this.bars.length - 1] = bar
    if (appended) this.syncAxis()
    const data = this.mainData()
    const point = data[data.length - 1]
    if (point) this.main.update(point)
    this.renderIndicators(false)
    if (this.hoverIndex === null) this.emitLegend()
  }

  setType(type: ChartType): void {
    if (type === this.type) return
    this.main.detachPrimitive(this.layer)
    this.chart.removeSeries(this.main)
    this.type = type
    this.main = this.createMain(type)
    this.applyPriceFormat()
    this.main.setData(this.mainData())
  }

  /** Applies to the price pane only; indicator panes always stay linear. */
  setScaleMode(mode: ScaleMode): void {
    this.scaleMode = mode
    this.chart.priceScale('right', 0).applyOptions({ mode: SCALE_MODES[mode], autoScale: true })
  }

  setIndicators(instances: IndicatorInstance[]): void {
    this.instances = instances
    this.rebuildIndicators()
  }

  setTheme(theme: ChartTheme): void {
    this.theme = theme
    this.chart.applyOptions({
      layout: {
        background: { color: theme.bg },
        textColor: theme.muted,
        panes: { separatorColor: theme.border, separatorHoverColor: theme.grid },
      },
      grid: { vertLines: { color: theme.grid }, horzLines: { color: theme.grid } },
      rightPriceScale: { borderColor: theme.border },
      timeScale: { borderColor: theme.border },
    })
    this.main.applyOptions(this.mainOptions(this.type))
    this.layer.setTheme(theme)
    this.rebuildIndicators()
  }

  resetView(): void {
    this.chart.priceScale('right').applyOptions({ autoScale: true })
    this.chart.timeScale().scrollToRealTime()
  }

  screenshot(): HTMLCanvasElement {
    return this.chart.takeScreenshot(true, false)
  }

  destroy(): void {
    this.chart.remove()
  }

  // --- internals ---

  private createMain(type: ChartType): ISeriesApi<SeriesType> {
    const opts = this.mainOptions(type)
    const series: ISeriesApi<SeriesType> =
      type === 'bars'
        ? this.chart.addSeries(BarSeries, opts)
        : type === 'line'
          ? this.chart.addSeries(LineSeries, opts)
          : type === 'area'
            ? this.chart.addSeries(AreaSeries, opts)
            : this.chart.addSeries(CandlestickSeries, opts)
    series.attachPrimitive(this.layer)
    return series
  }

  private mainOptions(type: ChartType): Record<string, unknown> {
    const { up, down } = this.theme
    switch (type) {
      case 'hollow':
        return {
          upColor: 'rgba(0,0,0,0)',
          downColor: down,
          borderUpColor: up,
          borderDownColor: down,
          wickUpColor: up,
          wickDownColor: down,
        }
      case 'bars':
        return { upColor: up, downColor: down, thinBars: false }
      case 'line':
        return { color: this.theme.text, lineWidth: 2 }
      case 'area':
        return {
          lineColor: up,
          topColor: withAlpha(up, 0.35),
          bottomColor: withAlpha(up, 0.02),
          lineWidth: 2,
        }
      default:
        return {
          upColor: up,
          downColor: down,
          borderUpColor: up,
          borderDownColor: down,
          wickUpColor: up,
          wickDownColor: down,
        }
    }
  }

  private mainData() {
    const source = this.type === 'heikin' ? heikinAshi(this.bars) : this.bars
    if (this.type === 'line' || this.type === 'area') {
      return source.map((b) => ({ time: b.time as UTCTimestamp, value: b.close }))
    }
    return source.map((b) => ({
      time: b.time as UTCTimestamp,
      open: b.open,
      high: b.high,
      low: b.low,
      close: b.close,
    }))
  }

  private syncAxis(): void {
    this.layer.axis = new TimeAxis(
      this.bars.map((b) => b.time),
      this.step,
    )
    this.layer.formatSpan = formatSpan
  }

  private applyPriceFormat(): void {
    const ref = this.bars[this.bars.length - 1]?.close ?? 1
    const precision = ref >= 100 ? 2 : ref >= 1 ? 4 : ref >= 0.01 ? 6 : 8
    const minMove = 10 ** -precision
    this.main.applyOptions({ priceFormat: { type: 'price', precision, minMove } })
    this.layer.formatPrice = (p) => p.toFixed(precision)
  }

  private rebuildIndicators(): void {
    for (const view of this.views.values()) {
      for (const s of view.series) this.chart.removeSeries(s)
    }
    this.views.clear()
    let pane = 1
    for (const instance of this.instances) {
      const def = INDICATORS[instance.kind]
      const target = def.placement === 'overlay' ? 0 : pane++
      const outputs = def.compute(this.bars, instance.params, instance.color)
      const series = outputs.map((o) => this.addOutputSeries(o, target, instance))
      const guides = (def.guides ?? []).map((price) =>
        (series[0] as ISeriesApi<SeriesType>).createPriceLine({
          price,
          color: this.theme.muted,
          lineStyle: LineStyle.Dashed,
          lineWidth: 1,
          axisLabelVisible: false,
        }),
      )
      this.views.set(instance.id, { instance, series, outputs, guides })
    }
    const panes = this.chart.panes()
    panes[0]?.setStretchFactor(3)
    for (const p of panes.slice(1)) p.setStretchFactor(1)
    // New panes can pick up the price pane's scale mode; pin it back.
    this.chart.priceScale('right', 0).applyOptions({ mode: SCALE_MODES[this.scaleMode] })
    this.renderIndicators(true)
  }

  private addOutputSeries(
    o: Output,
    pane: number,
    inst: IndicatorInstance,
  ): ISeriesApi<SeriesType> {
    const visible = inst.visible
    const common = { lastValueVisible: false, priceLineVisible: false, visible }
    if (o.style === 'histogram') {
      const isVolume = inst.kind === 'volume'
      const s = this.chart.addSeries(
        HistogramSeries,
        {
          ...common,
          priceScaleId: isVolume ? 'volume' : undefined,
          priceFormat: isVolume ? { type: 'volume' } : undefined,
        },
        pane,
      )
      if (isVolume) {
        this.chart.priceScale('volume').applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } })
      } else if (pane > 0) {
        s.priceScale().applyOptions({ mode: PriceScaleMode.Normal })
      }
      return s
    }
    const line = this.chart.addSeries(
      LineSeries,
      {
        ...common,
        color: o.color,
        lineWidth: o.faint ? 1 : 2,
        lineVisible: o.style !== 'dots',
        pointMarkersVisible: o.style === 'dots',
        pointMarkersRadius: 2,
        crosshairMarkerVisible: o.style !== 'dots',
      },
      pane,
    )
    if (pane > 0) line.priceScale().applyOptions({ mode: PriceScaleMode.Normal })
    return line
  }

  /** Recomputes indicator values. `full` resets data; otherwise only the tail moves. */
  private renderIndicators(full: boolean): void {
    for (const view of this.views.values()) {
      const def = INDICATORS[view.instance.kind]
      view.outputs = def.compute(this.bars, view.instance.params, view.instance.color)
      view.outputs.forEach((o, i) => {
        const s = view.series[i]
        if (!s) return
        const data = this.outputData(o)
        if (full) {
          s.setData(data)
          return
        }
        const last = data[data.length - 1]
        if (last) s.update(last)
      })
    }
  }

  private outputData(o: Output) {
    const { up, down } = this.theme
    const out = []
    for (let i = 0; i < this.bars.length; i++) {
      const bar = this.bars[i] as Bar
      const v = o.values[i]
      const time = bar.time as UTCTimestamp
      if (v == null) {
        out.push({ time })
        continue
      }
      const tone = o.tones?.[i]
      const color = tone
        ? withAlpha(tone === 'up' ? up : down, o.key === 'volume' ? 0.45 : 0.75)
        : undefined
      out.push(color ? { time, value: v, color } : { time, value: v })
    }
    return out
  }

  private onCrosshair(p: MouseEventParams<Time>): void {
    this.hoverIndex = p.logical == null || p.time == null ? null : Math.round(p.logical)
    this.emitLegend()
  }

  private emitLegend(): void {
    if (!this.legendListener) return
    const n = this.bars.length
    const index = Math.min(n - 1, Math.max(0, this.hoverIndex ?? n - 1))
    const values = new Map<string, (number | null)[]>()
    for (const [id, view] of this.views) {
      values.set(
        id,
        view.outputs.map((o) => o.values[index] ?? null),
      )
    }
    this.legendListener({
      bar: this.bars[index] ?? null,
      previousClose: this.bars[index - 1]?.close ?? null,
      values,
    })
  }
}

const SCALE_MODES: Record<ScaleMode, PriceScaleMode> = {
  normal: PriceScaleMode.Normal,
  log: PriceScaleMode.Logarithmic,
  percent: PriceScaleMode.Percentage,
}

function withAlpha(hex: string, alpha: number): string {
  const m = /^#([0-9a-f]{6})$/i.exec(hex)
  if (!m?.[1]) return hex
  const n = Number.parseInt(m[1], 16)
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`
}

const timeFmt = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' })
const dayFmt = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short' })
const monthFmt = new Intl.DateTimeFormat(undefined, { month: 'short', year: '2-digit' })
const yearFmt = new Intl.DateTimeFormat(undefined, { year: 'numeric' })
const fullFmt = new Intl.DateTimeFormat(undefined, {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
  year: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
})

/** Axis labels in the viewer's local time zone. */
function tickMark(time: Time, type: TickMarkType): string {
  const d = new Date((time as number) * 1000)
  switch (type) {
    case TickMarkType.Year:
      return yearFmt.format(d)
    case TickMarkType.Month:
      return monthFmt.format(d)
    case TickMarkType.DayOfMonth:
      return dayFmt.format(d)
    default:
      return timeFmt.format(d)
  }
}

function fullTime(t: UTCTimestamp): string {
  return fullFmt.format(new Date(t * 1000))
}

export function formatSpan(seconds: number): string {
  const m = Math.round(seconds / 60)
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  if (h < 48) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`
  const d = Math.floor(h / 24)
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`
}
