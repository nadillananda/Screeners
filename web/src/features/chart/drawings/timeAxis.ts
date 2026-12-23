/**
 * Maps bar times to the chart's logical index and back. Inside the loaded
 * data it follows the real bar times; past either end it steps by the bar
 * interval, so drawings can sit in the empty area to the right of the chart.
 */
export class TimeAxis {
  constructor(
    private readonly times: readonly number[],
    private readonly step: number,
  ) {}

  get length(): number {
    return this.times.length
  }

  toLogical(time: number): number {
    const t = this.times
    const first = t[0]
    const last = t[t.length - 1]
    if (first === undefined || last === undefined) return 0
    if (time <= first) return (time - first) / this.step
    if (time >= last) return t.length - 1 + (time - last) / this.step
    let lo = 0
    let hi = t.length - 1
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1
      if ((t[mid] as number) <= time) lo = mid
      else hi = mid
    }
    const a = t[lo] as number
    const b = t[hi] as number
    return lo + (time - a) / (b - a)
  }

  toTime(logical: number): number {
    const t = this.times
    const first = t[0]
    const last = t[t.length - 1]
    if (first === undefined || last === undefined) return 0
    if (logical <= 0) return first + logical * this.step
    if (logical >= t.length - 1) return last + (logical - (t.length - 1)) * this.step
    const lo = Math.floor(logical)
    const a = t[lo] as number
    const b = t[lo + 1] as number
    return a + (b - a) * (logical - lo)
  }

  /** Bars between two times, rounded. */
  barsBetween(a: number, b: number): number {
    return Math.round(Math.abs(this.toLogical(b) - this.toLogical(a)))
  }
}
