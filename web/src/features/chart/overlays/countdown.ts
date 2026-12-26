/**
 * Time left in the current bar, shown on the price axis just under the
 * last price, like a clock counting down to the close.
 */
import type {
  ISeriesApi,
  ISeriesPrimitive,
  ISeriesPrimitiveAxisView,
  SeriesAttachedParameter,
  SeriesType,
  Time,
} from 'lightweight-charts'

/** `mm:ss` under an hour, `h:mm:ss` under a day, then `3d 04h`. */
export function formatLeft(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  const d = Math.floor(s / 86_400)
  const h = Math.floor((s % 86_400) / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  const two = (n: number) => String(n).padStart(2, '0')
  if (d > 0) return `${d}d ${two(h)}h`
  if (h > 0) return `${h}:${two(m)}:${two(sec)}`
  return `${two(m)}:${two(sec)}`
}

export class Countdown implements ISeriesPrimitive<Time> {
  /** Last bar's open (Unix s), bar length (s) and close. Set by the controller. */
  open = 0
  step = 60
  price: number | null = null
  color = '#5b6675'
  enabled = true
  private series: ISeriesApi<SeriesType> | null = null
  private timer: ReturnType<typeof setInterval> | null = null
  private readonly label: ISeriesPrimitiveAxisView

  constructor() {
    this.label = {
      coordinate: () => {
        const y = this.price == null ? null : this.series?.priceToCoordinate(this.price)
        // Just under the last-price label.
        return y == null ? -100 : y + 19
      },
      text: () => formatLeft(this.open + this.step - Date.now() / 1000),
      textColor: () => '#ffffff',
      backColor: () => this.color,
      visible: () => this.enabled && this.price != null,
      tickVisible: () => false,
    }
  }

  attached({ series, requestUpdate }: SeriesAttachedParameter<Time>): void {
    this.series = series
    this.timer = setInterval(requestUpdate, 1000)
  }

  detached(): void {
    if (this.timer) clearInterval(this.timer)
    this.timer = null
    this.series = null
  }

  priceAxisViews(): readonly ISeriesPrimitiveAxisView[] {
    return [this.label]
  }

  updateAllViews(): void {}
}
