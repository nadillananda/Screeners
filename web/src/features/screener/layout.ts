/**
 * Column order, widths and visibility for the screener table. Plain data so
 * it can live in local storage, sync to an account and ride along with a
 * shared screen. Anything read back is checked with `normalizeLayout`.
 */

export interface ColumnLayout {
  /** Movable column ids in display order. */
  order: string[]
  /** Width in pixels for columns the user resized. */
  widths: Record<string, number>
  hidden: string[]
  /** Format version, for hiding columns added since (see `withAddedHidden`). */
  v?: number
  /** Shorter rows that fit more on screen. */
  density?: 'compact'
}

/** Columns that start hidden, and the layout version that added them. */
export interface AddedHidden {
  v: number
  ids: readonly string[]
}

/** Star and symbol always come first and cannot be hidden or moved. */
export const PINNED = ['watch', 'symbol'] as const
export const MIN_WIDTH = 56
export const MAX_WIDTH = 480

export const EMPTY_LAYOUT: ColumnLayout = { order: [], widths: {}, hidden: [] }

const isPinned = (id: string) => (PINNED as readonly string[]).includes(id)

/** Keeps known ids only, drops duplicates, clamps widths. */
export function normalizeLayout(raw: unknown, known: readonly string[]): ColumnLayout {
  if (raw == null || typeof raw !== 'object') return EMPTY_LAYOUT
  const r = raw as Record<string, unknown>
  const ids = (v: unknown) =>
    Array.isArray(v)
      ? [...new Set(v.filter((x): x is string => typeof x === 'string' && known.includes(x)))]
      : []
  const widths: Record<string, number> = {}
  if (r.widths && typeof r.widths === 'object') {
    for (const [id, w] of Object.entries(r.widths as Record<string, unknown>)) {
      if (known.includes(id) && typeof w === 'number' && Number.isFinite(w)) {
        widths[id] = clampWidth(w)
      }
    }
  }
  return {
    order: ids(r.order).filter((id) => !isPinned(id)),
    widths,
    hidden: ids(r.hidden).filter((id) => !isPinned(id)),
    ...(typeof r.v === 'number' ? { v: r.v } : {}),
    ...(r.density === 'compact' ? { density: 'compact' as const } : {}),
  }
}

/**
 * Hides the columns added (hidden by default) after `layout` was saved, and
 * stamps it with `version`. A layout already at `version` is left alone, so
 * a column the user turned on stays on.
 */
export function withAddedHidden(
  layout: ColumnLayout,
  added: readonly AddedHidden[],
  version: number,
): ColumnLayout {
  const from = layout.v ?? 1
  if (from >= version) return layout
  const extra = added.filter((a) => a.v > from).flatMap((a) => a.ids)
  return { ...layout, hidden: [...new Set([...layout.hidden, ...extra])], v: version }
}

export function clampWidth(w: number): number {
  return Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, w)))
}

/** Every column id in display order: pinned first, then the saved order, then new columns. */
export function orderedIds(all: readonly string[], layout: ColumnLayout): string[] {
  const movable = all.filter((id) => !isPinned(id))
  const saved = layout.order.filter((id) => movable.includes(id))
  const rest = movable.filter((id) => !saved.includes(id))
  return [...all.filter(isPinned), ...saved, ...rest]
}

/** Moves `id` to sit at `toIndex` among the movable columns. */
export function moveColumn(
  layout: ColumnLayout,
  all: readonly string[],
  id: string,
  toIndex: number,
): ColumnLayout {
  if (isPinned(id)) return layout
  const movable = orderedIds(all, layout).filter((x) => !isPinned(x))
  const from = movable.indexOf(id)
  if (from < 0) return layout
  const to = Math.max(0, Math.min(movable.length - 1, toIndex))
  if (from === to) return layout
  movable.splice(from, 1)
  movable.splice(to, 0, id)
  return { ...layout, order: movable }
}

/** Index of `id` among the movable columns, or -1. */
export function movableIndex(all: readonly string[], layout: ColumnLayout, id: string): number {
  return orderedIds(all, layout)
    .filter((x) => !isPinned(x))
    .indexOf(id)
}

export function resizeColumn(layout: ColumnLayout, id: string, width: number | null): ColumnLayout {
  const widths = { ...layout.widths }
  if (width == null) delete widths[id]
  else widths[id] = clampWidth(width)
  return { ...layout, widths }
}

export function toggleHidden(layout: ColumnLayout, id: string): ColumnLayout {
  if (isPinned(id)) return layout
  const hidden = layout.hidden.includes(id)
    ? layout.hidden.filter((x) => x !== id)
    : [...layout.hidden, id]
  return { ...layout, hidden }
}

/** CSS grid tracks for the visible columns. */
export function gridTracks(
  ids: readonly string[],
  layout: ColumnLayout,
  defaults: Record<string, string>,
  fallback: string,
): string {
  return ids
    .map((id) => {
      const w = layout.widths[id]
      return w != null ? `${w}px` : (defaults[id] ?? fallback)
    })
    .join(' ')
}

/**
 * The narrowest the table may get before it scrolls sideways: each resized
 * column at its width, every other column at the minimum of its track.
 */
export function minTableWidth(
  ids: readonly string[],
  layout: ColumnLayout,
  defaults: Record<string, string>,
  fallback: string,
): number {
  return ids.reduce((sum, id) => {
    const set = layout.widths[id]
    if (set != null) return sum + set
    const min = /(\d+(?:\.\d+)?)px/.exec(defaults[id] ?? fallback)
    return sum + (min ? Number(min[1]) : 0)
  }, 0)
}

/** True when `layout` shows the default columns in the default order and widths. */
export function isDefaultLayout(
  layout: ColumnLayout,
  defaults: ColumnLayout = EMPTY_LAYOUT,
): boolean {
  const hidden = new Set(layout.hidden)
  return (
    layout.order.length === 0 &&
    layout.density === defaults.density &&
    Object.keys(layout.widths).length === 0 &&
    hidden.size === defaults.hidden.length &&
    defaults.hidden.every((id) => hidden.has(id))
  )
}
