import { type FormEvent, useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import { type Preset, saveScreen } from '../../lib/api'
import type { Field } from '../../lib/protocol/Field'
import styles from './Controls.module.css'
import { COLUMN_HELP, OPTIONAL_COLUMNS } from './columns'
import { describeCondition, FIELDS, MAX_CONDITIONS, makeRule, OPS, type Op } from './fields'
import { useScreenerStore } from './store'

const TABS: readonly { label: string; quotes: string[]; title: string }[] = [
  { label: 'USD', quotes: ['USDT', 'USDC'], title: 'Pairs priced in USDT or USDC' },
  { label: 'USDT', quotes: ['USDT'], title: 'Pairs priced in USDT' },
  { label: 'USDC', quotes: ['USDC'], title: 'Pairs priced in USDC' },
  { label: 'All', quotes: [], title: 'Every tracked pair' },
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
  const setView = useScreenerStore((s) => s.setView)
  const removeCondition = useScreenerStore((s) => s.removeCondition)
  const clearConditions = useScreenerStore((s) => s.clearConditions)
  const [adding, setAdding] = useState(false)
  const quoteKey = base.quotes.join(',')

  const share = async () => {
    const preset = presets.find((p) => p.slug === activePreset)
    const name = sharedName ?? preset?.name ?? 'Custom screen'
    try {
      const saved = await saveScreen(name, base)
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

        <SearchBox />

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
          onClick={share}
          title="Save this screen and copy a link to it"
        >
          {icons.link}
          <span className={styles.hideSmall}>Share</span>
        </button>
      </div>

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

function ColumnsMenu() {
  const hidden = useScreenerStore((s) => s.hiddenColumns)
  const toggleColumn = useScreenerStore((s) => s.toggleColumn)
  return (
    <Menu
      label="Columns"
      align="right"
      trigger={(t) => (
        <button type="button" className={ui.button} {...t}>
          {icons.columns}
          <span className={styles.hideSmall}>Columns</span>
        </button>
      )}
    >
      {() =>
        OPTIONAL_COLUMNS.map((id) => {
          const meta = COLUMN_HELP[id]
          return (
            <button
              key={id}
              type="button"
              role="menuitemcheckbox"
              aria-checked={!hidden.includes(id)}
              className={ui.menuItem}
              title={meta?.help}
              onClick={() => toggleColumn(id)}
            >
              <span className={styles.check} aria-hidden="true">
                {hidden.includes(id) ? '' : '✓'}
              </span>
              {meta?.label ?? id}
            </button>
          )
        })
      }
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
