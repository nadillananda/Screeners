import { type FormEvent, useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import { type Preset, saveScreen } from '../../lib/api'
import { exchangeName } from '../../lib/exchanges'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { Field } from '../../lib/protocol/Field'
import { useAccountStore } from '../account/store'
import { CreateAlertDialog } from '../alerts/CreateAlertDialog'
import styles from './Controls.module.css'
import {
  ALL_COLUMN_IDS,
  COLUMN_GROUPS,
  COLUMN_HELP,
  groupColumns,
  OPTIONAL_COLUMNS,
} from './columnMeta'
import { downloadText, toCsv } from './csv'
import { describeCondition, FIELDS, MAX_CONDITIONS, makeRule, OPS, type Op } from './fields'
import { isDefaultLayout, orderedIds } from './layout'
import { ScreenerShortcuts } from './ScreenerShortcuts'
import { DEFAULT_LAYOUT, useScreenerStore } from './store'

const TABS: readonly { label: string; quotes: string[]; title: string }[] = [
  { label: 'All', quotes: [], title: 'Every tracked pair' },
  { label: 'USDT', quotes: ['USDT'], title: 'Pairs priced in USDT' },
  { label: 'USDC', quotes: ['USDC'], title: 'Pairs priced in USDC' },
  { label: 'USD', quotes: ['USD'], title: 'Pairs priced in US dollars' },
]

export function ScreenerControls({
  presets,
  onToast,
}: {
  presets: Preset[]
  onToast: (text: string) => void
}) {
  const base = useScreenerStore((s) => s.base)
  const view = useScreenerStore((s) => s.view)
  const activePreset = useScreenerStore((s) => s.activePreset)
  const sharedName = useScreenerStore((s) => s.sharedName)
  const watchCount = useScreenerStore((s) => s.watchlist.length)
  const applyPreset = useScreenerStore((s) => s.applyPreset)
  const setQuotes = useScreenerStore((s) => s.setQuotes)
  const setHideStables = useScreenerStore((s) => s.setHideStables)
  const setGroupByCoin = useScreenerStore((s) => s.setGroupByCoin)
  const setView = useScreenerStore((s) => s.setView)
  const removeCondition = useScreenerStore((s) => s.removeCondition)
  const clearConditions = useScreenerStore((s) => s.clearConditions)
  const accountStatus = useAccountStore((s) => s.status)
  const openAccount = useAccountStore((s) => s.open)
  const [adding, setAdding] = useState(false)
  const [alerting, setAlerting] = useState(false)
  const [shortcuts, setShortcuts] = useState(false)

  // "?" lists the shortcuts, as on the chart.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement | null)?.closest('input, select, textarea')
      if (e.key === '?' && !typing && !document.querySelector('[role=dialog]')) {
        e.preventDefault()
        setShortcuts(true)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const exportCsv = () => {
    const { rows, layout } = useScreenerStore.getState()
    const ids = orderedIds(ALL_COLUMN_IDS, layout).filter((id) => !layout.hidden.includes(id))
    const stamp = new Date().toISOString().slice(0, 16).replace(':', '')
    downloadText(toCsv(rows, ids), `screeners-${stamp}.csv`)
    onToast(`Saved ${rows.length} rows as CSV.`)
  }
  const quoteKey = base.quotes.join(',')
  const screenName = () =>
    sharedName ?? presets.find((p) => p.slug === activePreset)?.name ?? 'Custom screen'

  const alert = () => {
    if (accountStatus === 'signedIn') setAlerting(true)
    else openAccount('signIn', 'Sign in to get alerts. All it takes is a passkey.')
  }

  const share = async () => {
    const name = screenName()
    const { layout } = useScreenerStore.getState()
    try {
      const saved = await saveScreen(
        name,
        base,
        isDefaultLayout(layout, DEFAULT_LAYOUT) ? undefined : layout,
      )
      const url = `${window.location.origin}${window.location.pathname}?s=${saved.slug}`
      await navigator.clipboard?.writeText(url)
      onToast('Link copied. Anyone with it sees this screen.')
    } catch (err) {
      onToast(`Could not share: ${(err as Error).message}`)
    }
  }

  return (
    <section className={styles.bar} aria-label="Screen settings">
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={styles.presets} aria-label="Preset screens">
        {presets.map((preset) => (
          <button
            key={preset.slug}
            type="button"
            className={styles.preset}
            aria-pressed={preset.slug === activePreset}
            onClick={() => applyPreset(preset)}
          >
            {preset.name}
          </button>
        ))}
        {sharedName && <span className={styles.sharedTag}>Shared: {sharedName}</span>}
      </div>

      <div className={styles.row}>
        {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
        <div role="group" className={ui.segmented} aria-label="Which pairs">
          {TABS.map((t) => (
            <button
              key={t.label}
              type="button"
              title={t.title}
              aria-pressed={view === 'all' && quoteKey === t.quotes.join(',')}
              onClick={() => {
                setView('all')
                setQuotes(t.quotes)
              }}
            >
              {t.label}
            </button>
          ))}
          <button
            type="button"
            title="Only coins you starred"
            aria-pressed={view === 'watchlist'}
            onClick={() => setView(view === 'watchlist' ? 'all' : 'watchlist')}
          >
            <span className={styles.starTab}>{icons.starFilled}</span> Watchlist
            {watchCount > 0 && <span className={styles.count}>{watchCount}</span>}
          </button>
        </div>

        <button
          type="button"
          className={ui.button}
          aria-pressed={base.hide_stables}
          title="Hide pairs whose base is a stablecoin, fiat money or a gold token, like USDC/USDT or EUR/USDT"
          onClick={() => setHideStables(!base.hide_stables)}
        >
          <span className={styles.check} aria-hidden="true">
            {base.hide_stables ? '✓' : ''}
          </span>
          Hide stables
        </button>
        <button
          type="button"
          className={ui.button}
          aria-pressed={base.group_by_coin}
          title="Merge pairs of the same coin into one row: the busiest pair's numbers, the volume of all its pairs, and the gap between their prices"
          onClick={() => setGroupByCoin(!base.group_by_coin)}
        >
          <span className={styles.check} aria-hidden="true">
            {base.group_by_coin ? '✓' : ''}
          </span>
          One row per coin
        </button>

        <SearchBox />
        <ExchangeMenu />

        <span className={styles.spacer} />

        <button
          type="button"
          className={ui.button}
          aria-expanded={adding}
          onClick={() => setAdding((v) => !v)}
        >
          {icons.filter}
          Filters
          {base.conditions.length > 0 && (
            <span className={styles.count}>{base.conditions.length}</span>
          )}
        </button>
        <ColumnsMenu />
        <button
          type="button"
          className={ui.button}
          aria-label="Download CSV"
          title="Save the rows on screen as a CSV file"
          onClick={exportCsv}
        >
          {icons.download}
          <span className={styles.hideSmall}>CSV</span>
        </button>
        <button
          type="button"
          className={ui.button}
          aria-label="Share"
          onClick={share}
          title="Save this screen and copy a link to it"
        >
          {icons.link}
          <span className={styles.hideSmall}>Share</span>
        </button>
        {accountStatus !== 'off' && accountStatus !== 'loading' && (
          <button
            type="button"
            className={ui.button}
            aria-label="Alert"
            onClick={alert}
            title="Get told when a coin starts or stops matching this screen"
          >
            {icons.bell}
            <span className={styles.hideSmall}>Alert</span>
          </button>
        )}
      </div>
      {alerting && (
        <CreateAlertDialog defaultName={screenName()} onClose={() => setAlerting(false)} />
      )}
      {shortcuts && <ScreenerShortcuts onClose={() => setShortcuts(false)} />}

      {(base.conditions.length > 0 || adding) && (
        <div className={styles.row}>
          <ul className={styles.chips} aria-label="Active filters">
            {base.conditions.map((condition, i) => {
              const text = describeCondition(condition)
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: conditions have no id; position is identity
                <li key={i} className={styles.chip}>
                  {text}
                  <button
                    type="button"
                    className={styles.chipRemove}
                    aria-label={`Remove filter ${text}`}
                    onClick={() => removeCondition(i)}
                  >
                    {icons.close}
                  </button>
                </li>
              )
            })}
          </ul>
          {adding && base.conditions.length < MAX_CONDITIONS && (
            <AddCondition onDone={() => setAdding(false)} />
          )}
          {base.conditions.length > 1 && (
            <button type="button" className={styles.linkButton} onClick={clearConditions}>
              Clear all
            </button>
          )}
        </div>
      )}
    </section>
  )
}

function SearchBox() {
  const setSearch = useScreenerStore((s) => s.setSearch)
  const [text, setText] = useState(() => useScreenerStore.getState().search)
  const input = useRef<HTMLInputElement>(null)

  useEffect(() => {
    const timer = setTimeout(() => setSearch(text), 200)
    return () => clearTimeout(timer)
  }, [text, setSearch])

  // "/" jumps to search, like on many sites.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement | null)?.closest('input, select, textarea')
      if (e.key === '/' && !typing) {
        e.preventDefault()
        input.current?.focus()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  return (
    <label className={styles.search}>
      {icons.search}
      <span className="visually-hidden">Search coins</span>
      <input
        ref={input}
        className={ui.input}
        placeholder="Search coin"
        value={text}
        maxLength={24}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            setText('')
            e.currentTarget.blur()
          }
        }}
      />
      <kbd className={`${ui.kbd} ${styles.searchKey}`}>/</kbd>
    </label>
  )
}

/** Selectors must return stable values; a fresh `[]` each render loops forever. */
const NO_EXCHANGES: Exchange[] = []

/** Shown only when more than one exchange is live. */
function ExchangeMenu() {
  const live = useScreenerStore((s) => s.summary?.exchanges ?? NO_EXCHANGES)
  const chosen = useScreenerStore((s) => s.base.exchanges)
  const setExchanges = useScreenerStore((s) => s.setExchanges)
  if (live.length < 2) return null
  const label =
    chosen.length === 0
      ? 'All exchanges'
      : chosen.length === 1
        ? exchangeName(chosen[0] as Exchange)
        : `${chosen.length} exchanges`
  const toggle = (ex: Exchange) =>
    setExchanges(chosen.includes(ex) ? chosen.filter((e) => e !== ex) : [...chosen, ex])

  return (
    <Menu
      label="Exchanges"
      trigger={(t) => (
        <button type="button" className={ui.button} {...t} aria-pressed={chosen.length > 0}>
          {label}
          {icons.chevronDown}
        </button>
      )}
    >
      {() => (
        <>
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={chosen.length === 0}
            className={ui.menuItem}
            onClick={() => setExchanges([])}
          >
            <span className={styles.check} aria-hidden="true">
              {chosen.length === 0 ? '✓' : ''}
            </span>
            All exchanges
          </button>
          {live.map((ex) => (
            <button
              key={ex}
              type="button"
              role="menuitemcheckbox"
              aria-checked={chosen.includes(ex)}
              className={ui.menuItem}
              onClick={() => toggle(ex)}
            >
              <span className={styles.check} aria-hidden="true">
                {chosen.includes(ex) ? '✓' : ''}
              </span>
              {exchangeName(ex)}
            </button>
          ))}
        </>
      )}
    </Menu>
  )
}

function ColumnsMenu() {
  const layout = useScreenerStore((s) => s.layout)
  const toggleColumn = useScreenerStore((s) => s.toggleColumn)
  const moveColumn = useScreenerStore((s) => s.moveColumn)
  const resetColumns = useScreenerStore((s) => s.resetColumns)
  const setColumnsHidden = useScreenerStore((s) => s.setColumnsHidden)
  const setCompact = useScreenerStore((s) => s.setCompact)
  const ids = orderedIds(ALL_COLUMN_IDS, layout).filter((id) => OPTIONAL_COLUMNS.includes(id))

  // Moving re-orders the list, which can drop focus; put it back.
  const move = (id: string, to: number) => {
    moveColumn(id, to)
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`[data-column-item="${id}"]`)?.focus(),
    )
  }

  return (
    <Menu
      label="Columns"
      align="right"
      trigger={(t) => (
        <button type="button" className={ui.button} aria-label="Columns" {...t}>
          {icons.columns}
          <span className={styles.hideSmall}>Columns</span>
        </button>
      )}
    >
      {(close) => (
        <>
          <p className={styles.menuHeading}>Groups</p>
          {COLUMN_GROUPS.map((group) => {
            const groupIds = groupColumns(group)
            const shown = groupIds.filter((id) => !layout.hidden.includes(id)).length
            const state = shown === 0 ? false : shown === groupIds.length ? true : 'mixed'
            return (
              <button
                key={group}
                type="button"
                role="menuitemcheckbox"
                aria-checked={state}
                className={ui.menuItem}
                title={
                  state === true
                    ? `Hide every ${group.toLowerCase()} column`
                    : `Show every ${group.toLowerCase()} column`
                }
                onClick={() => setColumnsHidden(groupIds, state === true)}
              >
                <span className={styles.check} aria-hidden="true">
                  {state === true ? '✓' : state === 'mixed' ? '–' : ''}
                </span>
                {group}
                <span className={styles.groupCount}>
                  {shown}/{groupIds.length}
                </span>
              </button>
            )
          })}
          <p className={styles.menuHeading}>Display</p>
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={layout.density === 'compact'}
            className={ui.menuItem}
            title="Shorter rows, so more fit on screen"
            onClick={() => setCompact(layout.density !== 'compact')}
          >
            <span className={styles.check} aria-hidden="true">
              {layout.density === 'compact' ? '✓' : ''}
            </span>
            Compact rows
          </button>
          <p className={styles.menuHeading}>Columns</p>
          <p className={styles.menuNote}>
            Drag a header to move it, or its edge to resize. Alt + arrow keys move the focused
            column.
          </p>
          {ids.map((id, i) => {
            const meta = COLUMN_HELP[id]
            const label = meta?.label ?? id
            const shown = !layout.hidden.includes(id)
            return (
              <div key={id} className={styles.columnRow}>
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={shown}
                  aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  data-column-item={id}
                  className={ui.menuItem}
                  title={meta?.help}
                  onClick={() => toggleColumn(id)}
                  onKeyDown={(e) => {
                    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return
                    e.preventDefault()
                    move(id, i + (e.key === 'ArrowUp' ? -1 : 1))
                  }}
                >
                  <span className={styles.check} aria-hidden="true">
                    {shown ? '✓' : ''}
                  </span>
                  {label}
                  {meta?.group && <span className={styles.groupTag}>{meta.group}</span>}
                </button>
                <button
                  type="button"
                  tabIndex={-1}
                  className={styles.moveButton}
                  aria-label={`Move ${label} up`}
                  disabled={i === 0}
                  onClick={() => move(id, i - 1)}
                >
                  ↑
                </button>
                <button
                  type="button"
                  tabIndex={-1}
                  className={styles.moveButton}
                  aria-label={`Move ${label} down`}
                  disabled={i === ids.length - 1}
                  onClick={() => move(id, i + 1)}
                >
                  ↓
                </button>
              </div>
            )
          })}
          <button
            type="button"
            role="menuitem"
            className={`${ui.menuItem} ${styles.menuReset}`}
            disabled={isDefaultLayout(layout, DEFAULT_LAYOUT)}
            onClick={() => {
              resetColumns()
              close()
            }}
          >
            {icons.reset}
            Reset columns
          </button>
        </>
      )}
    </Menu>
  )
}

function AddCondition({ onDone }: { onDone: () => void }) {
  const addCondition = useScreenerStore((s) => s.addCondition)
  const [field, setField] = useState<Field>('rsi14')
  const [op, setOp] = useState<Op>('lt')
  const [a, setA] = useState('')
  const [b, setB] = useState('')
  const first = useRef<HTMLSelectElement>(null)
  const rule = makeRule(op, a, b)

  useEffect(() => first.current?.focus(), [])

  const submit = (e: FormEvent) => {
    e.preventDefault()
    if (!rule) return
    addCondition({ field, rule })
    setA('')
    setB('')
  }

  return (
    <form className={styles.add} onSubmit={submit} aria-label="Add filter">
      <label className={styles.field}>
        <span className="visually-hidden">Field</span>
        <select
          ref={first}
          className={ui.input}
          value={field}
          onChange={(e) => setField(e.target.value as Field)}
        >
          {FIELDS.map((f) => (
            <option key={f.field} value={f.field}>
              {f.label}
            </option>
          ))}
        </select>
      </label>
      <label className={styles.field}>
        <span className="visually-hidden">Operator</span>
        <select className={ui.input} value={op} onChange={(e) => setOp(e.target.value as Op)}>
          {OPS.map((o) => (
            <option key={o.op} value={o.op}>
              {o.label}
            </option>
          ))}
        </select>
      </label>
      <label className={styles.field}>
        <span className="visually-hidden">{op === 'between' ? 'From' : 'Value'}</span>
        <input
          className={`${ui.input} ${styles.number}`}
          inputMode="decimal"
          placeholder={op === 'between' ? 'from' : 'value'}
          value={a}
          onChange={(e) => setA(e.target.value)}
        />
      </label>
      {op === 'between' && (
        <label className={styles.field}>
          <span className="visually-hidden">To</span>
          <input
            className={`${ui.input} ${styles.number}`}
            inputMode="decimal"
            placeholder="to"
            value={b}
            onChange={(e) => setB(e.target.value)}
          />
        </label>
      )}
      <button type="submit" className={`${ui.button} ${ui.primary}`} disabled={!rule}>
        Add
      </button>
      <button type="button" className={styles.linkButton} onClick={onDone}>
        Done
      </button>
    </form>
  )
}
