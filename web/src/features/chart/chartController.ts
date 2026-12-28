/**
 * Owns one Lightweight Charts instance: the price series, indicator series
 * and panes, the overlays and the drawing layer. React components talk to
 * this class and never to the chart library directly.
 */
import {
  AreaSeries,
  BarSeries,
  BaselineSeries,
  CandlestickSeries,
  CrosshairMode,
  createChart,
  createTextWatermark,
  HistogramSeries,
  type IChartApi,
  type IPriceLine,
  type ISeriesApi,
  type ITextWatermarkPluginApi,
  LineSeries,
  LineStyle,
  LineType,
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
import { Countdown } from './overlays/countdown'
import { VolumeProfileOverlay } from './overlays/volumeProfile'
import {
  type Bar,
  type ChartSettings,
  type ChartType,
  DEFAULT_SETTINGS,
  heikinAshi,
  type ScaleMode,
} from './types'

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
  /** Compared pair id -> its close at the hovered bar. */
  compares: Map<string, number | null>
}

/** Another coin drawn over the chart for comparison. */
interface CompareLine {
  series: ISeriesApi<SeriesType>
  bars: Bar[]
}

interface IndicatorView {
  instance: IndicatorInstance
  series: ISeriesApi<SeriesType>[]
  outputs: Output[]
  guides: IPriceLine[]
  /** Indicators drawn by an overlay instead of series (volume profile). */
  overlay?: VolumeProfileOverlay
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
  private invert = false
  private settings: ChartSettings = DEFAULT_SETTINGS
  private bars: Bar[] = []
  /** The pair's decimals from its exchange tick size, when known. */
  private priceDecimals: number | null = null
  private step = 3600
  private views = new Map<string, IndicatorView>()
  private instances: IndicatorInstance[] = []
  private legendListener: ((d: LegendData) => void) | null = null
  private crosshairListener: ((time: number | null) => void) | null = null
  private olderListener: (() => void) | null = null
  private hoverIndex: number | null = null
  /** Index of the last bar shown while replaying; `null` when live. */
  private cut: number | null = null
  private readonly countdown = new Countdown()
  private watermark: ITextWatermarkPluginApi<Time> | null = null
  private watermarkLines: string[] = []
  private compares = new Map<string, CompareLine>()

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
        tickMarkFormatter: FORMATS.local.tick,
      },
      crosshair: { mode: CrosshairMode.Normal },
      localization: { timeFormatter: FORMATS.local.full },
    })
    this.layer = new DrawingLayer(theme)
    this.layer.bars = () => this.shown()
    this.main = this.createMain('candles')
    this.chart.subscribeCrosshairMove((p) => this.onCrosshair(p))
    this.chart.timeScale().subscribeVisibleLogicalRangeChange((range) => {
      if (!range) return
      if (range.from < PREFETCH_BARS && this.bars.length > 0) this.olderListener?.()
      if (this.type === 'baseline') this.updateBaseline(range.from)
    })
  }

  get series(): ISeriesApi<SeriesType> {
    return this.main
  }

  /** Every loaded bar, including ones hidden by a replay. */
  get data(): readonly Bar[] {
    return this.bars
  }

  get replaying(): boolean {
    return this.cut != null
  }

  /** The last bar shown during a replay. */
  get replayBar(): Bar | null {
    return this.cut == null ? null : (this.bars[this.cut] ?? null)
  }

  onLegend(fn: (d: LegendData) => void): void {
    this.legendListener = fn
  }

  onNeedOlder(fn: () => void): void {
    this.olderListener = fn
  }

  /** Called with the bar time under the crosshair, or `null` when it leaves. */
  onCrosshairTime(fn: ((time: number | null) => void) | null): void {
    this.crosshairListener = fn
  }

  /** Puts the crosshair on the bar that contains `time` (another chart's). */
  showCrosshairAt(time: number | null): void {
    const bars = this.shown()
    if (time == null || bars.length === 0) {
      this.chart.clearCrosshairPosition()
      return
    }
    let lo = 0
    let hi = bars.length - 1
    if (time < (bars[0] as Bar).time) {
      this.chart.clearCrosshairPosition()
      return
    }
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1
      if ((bars[mid] as Bar).time <= time) lo = mid
      else hi = mid - 1
    }
    const bar = bars[lo] as Bar
    this.chart.setCrosshairPosition(bar.close, bar.time as UTCTimestamp, this.main)
  }

  /** Replaces all data, e.g. after switching symbol or timeframe. */
  setData(bars: Bar[], stepSeconds: number): void {
    this.bars = bars
    this.step = stepSeconds
    this.cut = null
    this.syncAxis()
    this.applyPriceFormat()
    this.main.setData(this.mainData())
    for (const line of this.compares.values()) line.series.setData(this.compareData(line))
    this.renderIndicators(true)
    const n = bars.length
    this.chart.timeScale().setVisibleLogicalRange({
      from: Math.max(0, n - VISIBLE_BARS) as Logical,
      to: (n + 8) as Logical,
    })
    this.syncCountdown()
    this.emitLegend()
  }

  /** Adds older bars on the left without moving what the user is looking at. */
  prepend(older: Bar[]): void {
    const first = this.bars[0]?.time ?? Number.POSITIVE_INFINITY
    const fresh = older.filter((b) => b.time < first)
    if (fresh.length === 0) return
    const range = this.chart.timeScale().getVisibleLogicalRange()
    this.bars = [...fresh, ...this.bars]
    if (this.cut != null) this.cut += fresh.length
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
    // A replay keeps showing the past; live bars wait until it ends.
    if (this.cut != null) return
    const data = this.mainData()
    const point = data[data.length - 1]
    if (point) this.main.update(point)
    if (this.type === 'columns' && appended) this.main.setData(data)
    this.renderIndicators(false)
    this.syncCountdown()
    if (this.hoverIndex === null) this.emitLegend()
  }

  setType(type: ChartType): void {
    if (type === this.type) return
    this.detachOverlays()
    this.chart.removeSeries(this.main)
    this.type = type
    this.main = this.createMain(type)
    this.applyPriceFormat()
    this.main.setData(this.mainData())
    for (const view of this.views.values()) {
      if (view.overlay) this.main.attachPrimitive(view.overlay)
    }
    this.syncCountdown()
  }

  /** Applies to the price pane only; indicator panes always stay linear. */
  setScaleMode(mode: ScaleMode): void {
    this.scaleMode = mode
    this.applyScaleMode()
  }

  /**
   * Draws another pair over the chart. While any are shown the price scale
   * is in percent, so lines with different prices can be compared.
   */
  setCompare(pairId: string, bars: Bar[], color: string): void {
    let line = this.compares.get(pairId)
    if (!line) {
      const series = this.chart.addSeries(
        LineSeries,
        { color, lineWidth: 2, priceLineVisible: false, lastValueVisible: true },
        0,
      )
      line = { series, bars: [] }
      this.compares.set(pairId, line)
    }
    line.series.applyOptions({ color })
    line.bars = bars
    line.series.setData(this.compareData(line))
    this.applyScaleMode()
    this.emitLegend()
  }

  /** A live candle for a compared pair. */
  upsertCompare(pairId: string, bar: Bar): void {
    const line = this.compares.get(pairId)
    if (!line) return
    const last = line.bars[line.bars.length - 1]
    if (last && bar.time < last.time) return
    if (last && bar.time === last.time) line.bars[line.bars.length - 1] = bar
    else line.bars.push(bar)
    if (this.cut != null) return
    // Only bars the main chart also has, so the time axis stays the main one.
    if (this.bars.some((b) => b.time === bar.time)) {
      line.series.update({ time: bar.time as UTCTimestamp, value: bar.close })
    }
  }

  removeCompare(pairId: string): void {
    const line = this.compares.get(pairId)
    if (!line) return
    this.chart.removeSeries(line.series)
    this.compares.delete(pairId)
    this.applyScaleMode()
    this.emitLegend()
  }

  get comparing(): string[] {
    return [...this.compares.keys()]
  }

  setInvert(invert: boolean): void {
    this.invert = invert
    this.chart.priceScale('right', 0).applyOptions({ invertScale: invert })
  }

  setSettings(settings: ChartSettings): void {
    this.settings = settings
    const fmt = FORMATS[settings.timeZone]
    this.chart.applyOptions({
      grid: {
        vertLines: { visible: settings.grid, color: this.theme.grid },
        horzLines: { visible: settings.grid, color: this.theme.grid },
      },
      crosshair: {
        mode: settings.crosshair === 'magnet' ? CrosshairMode.Magnet : CrosshairMode.Normal,
      },
      timeScale: { tickMarkFormatter: fmt.tick },
      localization: { timeFormatter: fmt.full },
    })
    this.main.applyOptions({
      priceLineVisible: settings.priceLine,
      lastValueVisible: settings.priceLine,
    })
    this.syncWatermark()
    this.syncCountdown()
  }

  /** Text for the watermark, one entry per line. */
  setWatermark(lines: string[]): void {
    this.watermarkLines = lines
    this.syncWatermark()
  }

  setIndicators(instances: IndicatorInstance[]): void {
    this.instances = instances
    this.rebuildIndicators()
    // Show the new values now rather than on the next tick, which may be a
    // while on a quiet coin or never during a replay.
    if (this.hoverIndex === null) this.emitLegend()
  }

  /** Uses the pair's own price decimals on the price scale and labels. */
  setPriceDecimals(decimals: number | null): void {
    if (decimals === this.priceDecimals) return
    this.priceDecimals = decimals
    if (this.bars.length > 0) this.applyPriceFormat()
  }

  setTheme(theme: ChartTheme): void {
    this.theme = theme
    this.chart.applyOptions({
      layout: {
        background: { color: theme.bg },
        textColor: theme.muted,
        panes: { separatorColor: theme.border, separatorHoverColor: theme.grid },
      },
      grid: {
        vertLines: { color: theme.grid, visible: this.settings.grid },
        horzLines: { color: theme.grid, visible: this.settings.grid },
      },
      rightPriceScale: { borderColor: theme.border },
      timeScale: { borderColor: theme.border },
    })
    this.main.applyOptions(this.mainOptions(this.type))
    if (this.type === 'columns') this.main.setData(this.mainData())
    this.layer.setTheme(theme)
    this.syncWatermark()
    this.syncCountdown()
    this.rebuildIndicators()
  }

  resetView(): void {
    this.chart.priceScale('right').applyOptions({ autoScale: true })
    this.chart.timeScale().scrollToRealTime()
  }

  screenshot(): HTMLCanvasElement {
    return this.chart.takeScreenshot(true, false)
  }

  /** The bar index under an x coordinate in the price pane. */
  indexAt(x: number): number | null {
    const logical = this.chart.timeScale().coordinateToLogical(x)
    if (logical == null || this.bars.length === 0) return null
    return Math.min(this.bars.length - 1, Math.max(0, Math.round(logical)))
  }

  /** Starts a replay that shows bars up to `index` and hides the rest. */
  startReplay(index: number): void {
    this.cut = Math.min(this.bars.length - 1, Math.max(0, index))
    this.refreshShown()
  }

  /** Moves the replay by `delta` bars. Returns false at either end. */
  stepReplay(delta: number): boolean {
    if (this.cut == null) return false
    const next = Math.min(this.bars.length - 1, Math.max(0, this.cut + delta))
    if (next === this.cut) return false
    this.cut = next
    this.refreshShown()
    // Keep the newest shown bar in view, a little in from the right edge.
    const range = this.chart.timeScale().getVisibleLogicalRange()
    if (range && next > range.to - 4) {
      const span = range.to - range.from
      this.chart.timeScale().setVisibleLogicalRange({
        from: (next + 6 - span) as Logical,
        to: (next + 6) as Logical,
      })
    }
    return next < this.bars.length - 1
  }

  /** Ends a replay and shows every bar again, live. */
  stopReplay(): void {
    if (this.cut == null) return
    this.cut = null
    this.refreshShown()
    this.chart.timeScale().scrollToRealTime()
  }

  destroy(): void {
    this.watermark?.detach()
    // Stop watching the container's size first; a resize landing after
    // `remove` would touch disposed canvases.
    this.chart.applyOptions({ autoSize: false })
    this.chart.remove()
  }

  // --- internals ---

  /** What the chart shows: every bar, or the ones before the replay cut. */
  private shown(): Bar[] {
    return this.cut == null ? this.bars : this.bars.slice(0, this.cut + 1)
  }

  private compareData(line: CompareLine) {
    const times = new Set(this.shown().map((b) => b.time))
    return line.bars
      .filter((b) => times.has(b.time))
      .map((b) => ({ time: b.time as UTCTimestamp, value: b.close }))
  }

  private applyScaleMode(): void {
    const mode = this.compares.size > 0 ? PriceScaleMode.Percentage : SCALE_MODES[this.scaleMode]
    this.chart
      .priceScale('right', 0)
      .applyOptions({ mode, autoScale: true, invertScale: this.invert })
  }

  private refreshShown(): void {
    for (const line of this.compares.values()) line.series.setData(this.compareData(line))
    this.main.setData(this.mainData())
    this.renderIndicators(true)
    this.syncCountdown()
    this.emitLegend()
  }

  private createMain(type: ChartType): ISeriesApi<SeriesType> {
    const opts = {
      ...this.mainOptions(type),
      priceLineVisible: this.settings.priceLine,
      lastValueVisible: this.settings.priceLine,
    }
    let series: ISeriesApi<SeriesType>
    switch (type) {
      case 'bars':
        series = this.chart.addSeries(BarSeries, opts)
        break
      case 'line':
      case 'linemarkers':
      case 'stepline':
        series = this.chart.addSeries(LineSeries, opts)
        break
      case 'area':
        series = this.chart.addSeries(AreaSeries, opts)
        break
      case 'baseline':
        series = this.chart.addSeries(BaselineSeries, opts)
        break
      case 'columns':
        series = this.chart.addSeries(HistogramSeries, opts)
        break
      default:
        series = this.chart.addSeries(CandlestickSeries, opts)
    }
    series.attachPrimitive(this.layer)
    series.attachPrimitive(this.countdown)
    return series
  }

  private detachOverlays(): void {
    this.main.detachPrimitive(this.layer)
    this.main.detachPrimitive(this.countdown)
    for (const view of this.views.values()) {
      if (view.overlay) this.main.detachPrimitive(view.overlay)
    }
  }

  private mainOptions(type: ChartType): Record<string, unknown> {
    const { up, down, text } = this.theme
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
        return { color: text, lineWidth: 2 }
      case 'linemarkers':
        return { color: text, lineWidth: 2, pointMarkersVisible: true, pointMarkersRadius: 2 }
      case 'stepline':
        return { color: text, lineWidth: 2, lineType: LineType.WithSteps }
      case 'area':
        return {
          lineColor: up,
          topColor: withAlpha(up, 0.35),
          bottomColor: withAlpha(up, 0.02),
          lineWidth: 2,
        }
      case 'baseline':
        return {
          topLineColor: up,
          topFillColor1: withAlpha(up, 0.28),
          topFillColor2: withAlpha(up, 0.04),
          bottomLineColor: down,
          bottomFillColor1: withAlpha(down, 0.04),
          bottomFillColor2: withAlpha(down, 0.28),
          lineWidth: 2,
        }
      case 'columns':
        return { color: withAlpha(up, 0.7) }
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
    const bars = this.shown()
    const source = this.type === 'heikin' ? heikinAshi(bars) : bars
    switch (this.type) {
      case 'line':
      case 'linemarkers':
      case 'stepline':
      case 'area':
      case 'baseline':
        return source.map((b) => ({ time: b.time as UTCTimestamp, value: b.close }))
      case 'columns': {
        const { up, down } = this.theme
        return source.map((b, i) => {
          const prev = source[i - 1]?.close ?? b.open
          const color = withAlpha(b.close >= prev ? up : down, 0.7)
          return { time: b.time as UTCTimestamp, value: b.close, color }
        })
      }
      default:
        return source.map((b) => ({
          time: b.time as UTCTimestamp,
          open: b.open,
          high: b.high,
          low: b.low,
          close: b.close,
        }))
    }
  }

  /** The baseline sits at the close of the first visible bar. */
  private updateBaseline(from: number): void {
    const bars = this.shown()
    const bar = bars[Math.min(bars.length - 1, Math.max(0, Math.ceil(from)))]
    if (bar) this.main.applyOptions({ baseValue: { type: 'price', price: bar.close } })
  }

  private syncAxis(): void {
    this.layer.axis = new TimeAxis(
      this.bars.map((b) => b.time),
      this.step,
    )
    this.layer.formatSpan = formatSpan
  }

  private syncCountdown(): void {
    const last = this.shown()[this.shown().length - 1]
    this.countdown.open = last?.time ?? 0
    this.countdown.step = this.step
    this.countdown.price = last?.close ?? null
    this.countdown.enabled = this.settings.countdown && this.settings.priceLine && this.cut == null
    const prev = this.shown()[this.shown().length - 2]
    const up = last && prev ? last.close >= prev.close : true
    this.countdown.color = withAlpha(up ? this.theme.up : this.theme.down, 0.85)
  }

  private syncWatermark(): void {
    this.watermark?.detach()
    this.watermark = null
    const pane = this.chart.panes()[0]
    if (!this.settings.watermark || !pane || this.watermarkLines.length === 0) return
    const color = withAlpha(this.theme.muted, 0.14)
    this.watermark = createTextWatermark(pane, {
      horzAlign: 'center',
      vertAlign: 'center',
      lines: this.watermarkLines.map((text, i) => ({
        text,
        color,
        fontSize: i === 0 ? 56 : 20,
        fontFamily: 'system-ui, -apple-system, "Segoe UI", sans-serif',
      })),
    })
  }

  private applyPriceFormat(): void {
    const ref = this.bars[this.bars.length - 1]?.close ?? 1
    const precision = this.priceDecimals ?? (ref >= 100 ? 2 : ref >= 1 ? 4 : ref >= 0.01 ? 6 : 8)
    const minMove = 10 ** -precision
    this.main.applyOptions({ priceFormat: { type: 'price', precision, minMove } })
    this.layer.formatPrice = (p) => p.toFixed(precision)
  }

  private rebuildIndicators(): void {
    for (const view of this.views.values()) {
      for (const s of view.series) this.chart.removeSeries(s)
      if (view.overlay) this.main.detachPrimitive(view.overlay)
    }
    this.views.clear()
    let pane = 1
    for (const instance of this.instances) {
      const def = INDICATORS[instance.kind]
      if (def.custom === 'volumeProfile') {
        const overlay = new VolumeProfileOverlay(() => this.shown())
        overlay.rows = instance.params.rows ?? 24
        overlay.valueShare = (instance.params.value ?? 70) / 100
        overlay.color = instance.color
        overlay.up = this.theme.up
        overlay.down = this.theme.down
        overlay.visible = instance.visible
        this.main.attachPrimitive(overlay)
        this.views.set(instance.id, { instance, series: [], outputs: [], guides: [], overlay })
        continue
      }
      const target = def.placement === 'overlay' ? 0 : pane++
      const outputs = def.compute(this.shown(), instance.params, instance.color)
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
    this.applyScaleMode()
    this.renderIndicators(true)
    this.syncWatermark()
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
        lineType: o.style === 'step' ? LineType.WithSteps : LineType.Simple,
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
    const bars = this.shown()
    for (const view of this.views.values()) {
      if (view.overlay) {
        view.overlay.refresh()
        continue
      }
      const def = INDICATORS[view.instance.kind]
      view.outputs = def.compute(bars, view.instance.params, view.instance.color)
      view.outputs.forEach((o, i) => {
        const s = view.series[i]
        if (!s) return
        const data = this.outputData(o, bars)
        if (full) {
          s.setData(data)
          return
        }
        const last = data[data.length - 1]
        if (last) s.update(last)
      })
    }
  }

  private outputData(o: Output, bars: readonly Bar[]) {
    const { up, down } = this.theme
    const out = []
    for (let i = 0; i < bars.length; i++) {
      const bar = bars[i] as Bar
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
    // Only moves made by a person, not ones set from another chart.
    if (p.sourceEvent) this.crosshairListener?.(p.time == null ? null : (p.time as number))
    else if (p.time == null) this.crosshairListener?.(null)
  }

  private emitLegend(): void {
    if (!this.legendListener) return
    const bars = this.shown()
    const n = bars.length
    const index = Math.min(n - 1, Math.max(0, this.hoverIndex ?? n - 1))
    const values = new Map<string, (number | null)[]>()
    for (const [id, view] of this.views) {
      values.set(
        id,
        view.outputs.map((o) => o.values[index] ?? null),
      )
    }
    const time = bars[index]?.time
    const compares = new Map<string, number | null>()
    for (const [id, line] of this.compares) {
      compares.set(id, line.bars.find((b) => b.time === time)?.close ?? null)
    }
    this.legendListener({
      bar: bars[index] ?? null,
      previousClose: bars[index - 1]?.close ?? null,
      values,
      compares,
    })
  }
}

const SCALE_MODES: Record<ScaleMode, PriceScaleMode> = {
  normal: PriceScaleMode.Normal,
  log: PriceScaleMode.Logarithmic,
  percent: PriceScaleMode.Percentage,
  indexed: PriceScaleMode.IndexedTo100,
}

function withAlpha(hex: string, alpha: number): string {
  const m = /^#([0-9a-f]{6})$/i.exec(hex)
  if (!m?.[1]) return hex
  const n = Number.parseInt(m[1], 16)
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`
}

/** Axis and crosshair labels in the viewer's time zone or in UTC. */
function makeFormats(timeZone: string | undefined) {
  const zone = timeZone ? { timeZone } : {}
  const timeFmt = new Intl.DateTimeFormat(undefined, {
    hour: '2-digit',
    minute: '2-digit',
    ...zone,
  })
  const dayFmt = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short', ...zone })
  const monthFmt = new Intl.DateTimeFormat(undefined, { month: 'short', year: '2-digit', ...zone })
  const yearFmt = new Intl.DateTimeFormat(undefined, { year: 'numeric', ...zone })
  const fullFmt = new Intl.DateTimeFormat(undefined, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    year: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    ...zone,
  })
  const suffix = timeZone ? ' UTC' : ''
  return {
    tick(time: Time, type: TickMarkType): string {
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
    },
    full(t: Time): string {
      return fullFmt.format(new Date((t as UTCTimestamp) * 1000)) + suffix
    },
  }
}

const FORMATS = { local: makeFormats(undefined), utc: makeFormats('UTC') }

export function formatSpan(seconds: number): string {
  const m = Math.round(seconds / 60)
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  if (h < 48) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`
  const d = Math.floor(h / 24)
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`
}
