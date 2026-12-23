import { useTable } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { type CSSProperties, type KeyboardEvent, useMemo, useRef } from 'react'
import type { Row } from '../../lib/protocol/Row'
import { navigate } from '../../lib/router'
import { COLUMN_HELP, COLUMN_WIDTH, columns, DEFAULT_WIDTH, features } from './columns'
import { isField } from './fields'
import styles from './ScreenerTable.module.css'
import { useScreenerStore } from './store'

const ROW_HEIGHT = 34
const getRowId = (row: Row) => row.id

export function ScreenerTable() {
  const rows = useScreenerStore((s) => s.rows)
  const sort = useScreenerStore((s) => s.screen.sort)
  const status = useScreenerStore((s) => s.status)
  const view = useScreenerStore((s) => s.view)
  const watchCount = useScreenerStore((s) => s.watchlist.length)
  const search = useScreenerStore((s) => s.search)
  const hidden = useScreenerStore((s) => s.hiddenColumns)
  const toggleSort = useScreenerStore((s) => s.toggleSort)
  const scrollRef = useRef<HTMLDivElement>(null)

  const visibleColumns = useMemo(
    () => columns.filter((c) => !hidden.includes(String(c.id ?? ''))),
    [hidden],
  )
  const table = useTable({ features, columns: visibleColumns, data: rows, getRowId })
  const modelRows = table.getRowModel().rows
  const gridStyle = useMemo(
    () =>
      ({
        '--cols': visibleColumns.map((c) => COLUMN_WIDTH[String(c.id)] ?? DEFAULT_WIDTH).join(' '),
      }) as CSSProperties,
    [visibleColumns],
  )

  const virtualizer = useVirtualizer({
    count: modelRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    getItemKey: (index) => modelRows[index]?.id ?? index,
    overscan: 10,
    // The sticky header sits above the first row inside the scroller.
    scrollMargin: ROW_HEIGHT,
  })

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

  const empty =
    status !== 'live'
      ? 'Connecting to market data…'
      : view === 'watchlist' && watchCount === 0
        ? 'Your watchlist is empty. Tap the star next to any coin to add it.'
        : search.trim()
          ? `No coins match “${search.trim()}” with the current filters.`
          : 'No coins match this screen right now. Try removing a filter.'

  return (
    <div ref={scrollRef} className={styles.scroller}>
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
                return (
                  <th
                    key={header.id}
                    scope="col"
                    className={styles.headerCell}
                    aria-sort={
                      active ? (sort.dir === 'asc' ? 'ascending' : 'descending') : undefined
                    }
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
    </div>
  )
}
