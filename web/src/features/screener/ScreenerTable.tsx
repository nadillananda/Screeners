import { useTable } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import {
  type CSSProperties,
  type DragEvent,
  type KeyboardEvent,
  type PointerEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type { Row } from '../../lib/protocol/Row'
import { navigate } from '../../lib/router'
import { ALL_COLUMN_IDS, COLUMN_HELP, COLUMN_WIDTH, DEFAULT_WIDTH } from './columnMeta'
import { columns, features } from './columns'
import { isField, MAX_ROWS, PAGE_ROWS } from './fields'
import { gridTracks, MAX_WIDTH, MIN_WIDTH, minTableWidth, orderedIds, PINNED } from './layout'
import styles from './ScreenerTable.module.css'
import { useScreenerStore } from './store'

type Drop = { id: string; side: 'before' | 'after' }
const isPinned = (id: string) => (PINNED as readonly string[]).includes(id)
const byId = new Map(columns.map((c) => [String(c.id), c]))

const ROW_HEIGHT = 34
const COMPACT_ROW_HEIGHT = 26
const getRowId = (row: Row) => row.id

export function ScreenerTable() {
  const rows = useScreenerStore((s) => s.rows)
  const sort = useScreenerStore((s) => s.screen.sort)
  const status = useScreenerStore((s) => s.status)
  const loaded = useScreenerStore((s) => s.loaded)
  const fresh = useScreenerStore((s) => s.fresh)
  const total = useScreenerStore((s) => s.total)
  const limit = useScreenerStore((s) => s.base.limit)
  const setLimit = useScreenerStore((s) => s.setLimit)
  const view = useScreenerStore((s) => s.view)
  const watchCount = useScreenerStore((s) => s.watchlist.length)
  const search = useScreenerStore((s) => s.search)
  const layout = useScreenerStore((s) => s.layout)
  const toggleSort = useScreenerStore((s) => s.toggleSort)
  const moveColumn = useScreenerStore((s) => s.moveColumn)
  const scrollRef = useRef<HTMLDivElement>(null)
  const [dragging, setDragging] = useState<string | null>(null)
  const [drop, setDrop] = useState<Drop | null>(null)

  const visibleIds = useMemo(
    () => orderedIds(ALL_COLUMN_IDS, layout).filter((id) => !layout.hidden.includes(id)),
    [layout],
  )
  const visibleColumns = useMemo(
    () => visibleIds.map((id) => byId.get(id)).filter((c) => c !== undefined),
    [visibleIds],
  )
  const table = useTable({ features, columns: visibleColumns, data: rows, getRowId })
  const modelRows = table.getRowModel().rows
  const gridStyle = useMemo(
    () =>
      ({
        '--cols': gridTracks(visibleIds, layout, COLUMN_WIDTH, DEFAULT_WIDTH),
        '--min-width': `${minTableWidth(visibleIds, layout, COLUMN_WIDTH, DEFAULT_WIDTH)}px`,
      }) as CSSProperties,
    [visibleIds, layout],
  )

  // Header drag and drop. Only movable columns take part.
  const onDragStart = (e: DragEvent<HTMLTableCellElement>, id: string) => {
    e.dataTransfer.effectAllowed = 'move'
    e.dataTransfer.setData('text/plain', id)
    setDragging(id)
  }
  const onDragOver = (e: DragEvent<HTMLTableCellElement>, id: string) => {
    if (!dragging || dragging === id || isPinned(id)) return
    e.preventDefault()
    const box = e.currentTarget.getBoundingClientRect()
    const side = e.clientX < box.left + box.width / 2 ? 'before' : 'after'
    if (drop?.id !== id || drop.side !== side) setDrop({ id, side })
  }
  const onDrop = (e: DragEvent<HTMLTableCellElement>) => {
    e.preventDefault()
    if (dragging && drop) {
      const rest = orderedIds(ALL_COLUMN_IDS, layout).filter(
        (id) => !isPinned(id) && id !== dragging,
      )
      const at = rest.indexOf(drop.id)
      if (at >= 0) moveColumn(dragging, drop.side === 'after' ? at + 1 : at)
    }
    setDragging(null)
    setDrop(null)
  }
  const endDrag = () => {
    setDragging(null)
    setDrop(null)
  }

  const rowHeight = layout.density === 'compact' ? COMPACT_ROW_HEIGHT : ROW_HEIGHT
  const virtualizer = useVirtualizer({
    count: modelRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    getItemKey: (index) => modelRows[index]?.id ?? index,
    overscan: 10,
    // The sticky header sits above the first row inside the scroller.
    scrollMargin: ROW_HEIGHT,
  })

  // biome-ignore lint/correctness/useExhaustiveDependencies: re-measure only when the row height changes
  useEffect(() => virtualizer.measure(), [rowHeight])

  const focusRow = (index: number) => {
    const clamped = Math.max(0, Math.min(modelRows.length - 1, index))
    virtualizer.scrollToIndex(clamped)
    requestAnimationFrame(() => {
      scrollRef.current?.querySelector<HTMLElement>(`[data-index="${clamped}"]`)?.focus()
    })
  }

  const onRowKey = (e: KeyboardEvent<HTMLTableRowElement>, index: number, id: string) => {
    if (e.key === 'Enter') navigate({ chart: id })
    else if (e.key === 'ArrowDown') {
      e.preventDefault()
      focusRow(index + 1)
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      focusRow(index - 1)
    }
  }

  const empty = !loaded
    ? status === 'offline'
      ? 'Cannot reach the server. Retrying…'
      : 'Loading market data…'
    : view === 'watchlist' && watchCount === 0
      ? 'Your watchlist is empty. Tap the star next to any coin to add it.'
      : search.trim()
        ? `No coins match “${search.trim()}” with the current filters.`
        : 'No coins match this screen right now. Try removing a filter.'

  return (
    <div
      ref={scrollRef}
      className={styles.scroller}
      data-paused={loaded && !fresh}
      data-density={layout.density ?? 'comfortable'}
    >
      <table
        aria-label="Screener results. Press Enter on a row to open its chart."
        aria-rowcount={modelRows.length + 1}
        className={styles.table}
        style={gridStyle}
      >
        <thead className={styles.head}>
          {table.getHeaderGroups().map((group) => (
            <tr key={group.id} className={styles.row} aria-rowindex={1}>
              {group.headers.map((header) => {
                const id = header.column.id
                const sortable = isField(id)
                const active = sortable && sort.field === id
                const help = COLUMN_HELP[id]?.help
                const movable = !isPinned(id)
                return (
                  <th
                    key={header.id}
                    scope="col"
                    className={styles.headerCell}
                    aria-sort={
                      active ? (sort.dir === 'asc' ? 'ascending' : 'descending') : undefined
                    }
                    draggable={movable}
                    data-dragging={dragging === id}
                    data-drop={drop?.id === id ? drop.side : undefined}
                    onDragStart={movable ? (e) => onDragStart(e, id) : undefined}
                    onDragOver={(e) => onDragOver(e, id)}
                    onDragLeave={() => setDrop((d) => (d?.id === id ? null : d))}
                    onDrop={onDrop}
                    onDragEnd={endDrag}
                  >
                    {id === 'watch' ? (
                      <span className="visually-hidden">Watchlist</span>
                    ) : sortable ? (
                      <button
                        type="button"
                        className={styles.sortButton}
                        title={help ? `${help}. Click to sort.` : 'Click to sort'}
                        onClick={() => toggleSort(id)}
                      >
                        <table.FlexRender header={header} />
                        <span aria-hidden="true" className={styles.sortMark}>
                          {active ? (sort.dir === 'asc' ? '▲' : '▼') : ''}
                        </span>
                      </button>
                    ) : (
                      <span title={help}>
                        <table.FlexRender header={header} />
                      </span>
                    )}
                    {id !== 'watch' && <ResizeGrip id={id} label={COLUMN_HELP[id]?.label ?? id} />}
                  </th>
                )
              })}
            </tr>
          ))}
        </thead>

        <tbody className={styles.body} style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const row = modelRows[item.index]
            if (!row) return null
            const { stale, id } = row.original
            return (
              <tr
                key={row.id}
                data-index={item.index}
                aria-rowindex={item.index + 2}
                tabIndex={0}
                className={stale ? `${styles.row} ${styles.stale}` : styles.row}
                style={{
                  transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)`,
                }}
                onClick={() => navigate({ chart: id })}
                onKeyDown={(e) => onRowKey(e, item.index, id)}
              >
                {row.getAllCells().map((cell) => (
                  <td key={cell.id} className={styles.cell}>
                    <table.FlexRender cell={cell} />
                  </td>
                ))}
              </tr>
            )
          })}
        </tbody>
      </table>

      {modelRows.length === 0 && <p className={styles.empty}>{empty}</p>}
      <MoreRows
        shown={modelRows.length}
        total={total}
        limit={limit}
        onMore={() => setLimit(limit + PAGE_ROWS)}
      />
    </div>
  )
}

/** "Show more" under the table while the screen has more matches. */
function MoreRows({
  shown,
  total,
  limit,
  onMore,
}: {
  shown: number
  total: number
  limit: number
  onMore: () => void
}) {
  if (shown === 0 || total <= shown) return null
  const left = total - shown
  if (limit >= MAX_ROWS) {
    return (
      <p className={styles.more}>
        Showing {shown.toLocaleString('en-US')} of {total.toLocaleString('en-US')}. Add a filter or
        search to see the rest.
      </p>
    )
  }
  const next = Math.min(PAGE_ROWS, left, MAX_ROWS - limit)
  return (
    <p className={styles.more}>
      <button type="button" className={styles.moreButton} onClick={onMore}>
        Show {next} more
      </button>
      <span>
        {left.toLocaleString('en-US')} more match{left === 1 ? 'es' : ''} this screen
      </span>
    </p>
  )
}

const KEY_STEP = 8

/**
 * Drag a header's right edge to resize the column; arrow keys work when it
 * has focus (Shift for bigger steps) and a double-click resets it.
 */
function ResizeGrip({ id, label }: { id: string; label: string }) {
  const resize = useScreenerStore((s) => s.resizeColumn)
  const width = useScreenerStore((s) => s.layout.widths[id])

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    const th = e.currentTarget.parentElement
    if (!th || e.button !== 0) return
    e.preventDefault()
    e.stopPropagation()
    const grip = e.currentTarget
    const startX = e.clientX
    const startWidth = th.getBoundingClientRect().width
    grip.setPointerCapture(e.pointerId)
    const move = (ev: globalThis.PointerEvent) => resize(id, startWidth + ev.clientX - startX)
    const done = () => {
      grip.removeEventListener('pointermove', move)
      grip.removeEventListener('pointerup', done)
      grip.removeEventListener('pointercancel', done)
    }
    grip.addEventListener('pointermove', move)
    grip.addEventListener('pointerup', done)
    grip.addEventListener('pointercancel', done)
  }

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
    e.preventDefault()
    const current = width ?? e.currentTarget.parentElement?.getBoundingClientRect().width ?? 100
    const step = (e.shiftKey ? 4 : 1) * KEY_STEP
    resize(id, current + (e.key === 'ArrowRight' ? step : -step))
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: a focusable window splitter; <hr> cannot take focus or a value
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize ${label} column`}
      aria-valuemin={MIN_WIDTH}
      aria-valuemax={MAX_WIDTH}
      aria-valuenow={width}
      tabIndex={0}
      className={styles.grip}
      title="Drag to resize. Double-click to reset."
      draggable={false}
      onDragStart={(e) => e.preventDefault()}
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
      onDoubleClick={() => resize(id, null)}
    />
  )
}
