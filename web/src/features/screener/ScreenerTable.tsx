import { useTable } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { useRef } from 'react'
import type { Row } from '../../lib/protocol/Row'
import { columns, features } from './columns'
import { isField } from './fields'
import styles from './ScreenerTable.module.css'
import { useScreenerStore } from './store'

const ROW_HEIGHT = 32
const getRowId = (row: Row) => row.id

export function ScreenerTable() {
  const rows = useScreenerStore((s) => s.rows)
  const sort = useScreenerStore((s) => s.screen.sort)
  const status = useScreenerStore((s) => s.status)
  const toggleSort = useScreenerStore((s) => s.toggleSort)
  const scrollRef = useRef<HTMLDivElement>(null)

  const table = useTable({ features, columns, data: rows, getRowId })
  const modelRows = table.getRowModel().rows

  const virtualizer = useVirtualizer({
    count: modelRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    getItemKey: (index) => modelRows[index]?.id ?? index,
    overscan: 10,
    // The sticky header sits above the first row inside the scroller.
    scrollMargin: ROW_HEIGHT,
  })

  return (
    <div ref={scrollRef} className={styles.scroller}>
      <table
        aria-label="Screener results"
        aria-rowcount={modelRows.length + 1}
        className={styles.table}
      >
        <thead className={styles.head}>
          {table.getHeaderGroups().map((group) => (
            <tr key={group.id} className={styles.row} aria-rowindex={1}>
              {group.headers.map((header) => {
                const id = header.column.id
                const sortable = isField(id)
                const active = sortable && sort.field === id
                return (
                  <th
                    key={header.id}
                    scope="col"
                    className={styles.headerCell}
                    aria-sort={
                      active ? (sort.dir === 'asc' ? 'ascending' : 'descending') : undefined
                    }
                  >
                    {sortable ? (
                      <button
                        type="button"
                        className={styles.sortButton}
                        onClick={() => toggleSort(id)}
                      >
                        <table.FlexRender header={header} />
                        <span aria-hidden="true" className={styles.sortMark}>
                          {active ? (sort.dir === 'asc' ? '▲' : '▼') : ''}
                        </span>
                      </button>
                    ) : (
                      <table.FlexRender header={header} />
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
            const { stale } = row.original
            return (
              <tr
                key={row.id}
                aria-rowindex={item.index + 2}
                className={stale ? `${styles.row} ${styles.stale}` : styles.row}
                style={{
                  transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)`,
                }}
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

      {modelRows.length === 0 && (
        <p className={styles.empty}>
          {status === 'live' ? 'No coins match this screen right now.' : 'Waiting for market data…'}
        </p>
      )}
    </div>
  )
}
