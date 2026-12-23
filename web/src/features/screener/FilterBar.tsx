import { type FormEvent, useEffect, useRef, useState } from 'react'
import type { Preset } from '../../lib/api'
import type { Field } from '../../lib/protocol/Field'
import styles from './FilterBar.module.css'
import { describeCondition, FIELDS, MAX_CONDITIONS, makeRule, OPS, type Op } from './fields'
import { useScreenerStore } from './store'

const QUOTE_CHOICES: readonly { label: string; quotes: string[] }[] = [
  { label: 'USD stables', quotes: ['USDT', 'USDC'] },
  { label: 'USDT', quotes: ['USDT'] },
  { label: 'USDC', quotes: ['USDC'] },
  { label: 'All quotes', quotes: [] },
]

export function FilterBar({ presets }: { presets: Preset[] }) {
  const screen = useScreenerStore((s) => s.screen)
  const activePreset = useScreenerStore((s) => s.activePreset)
  const applyPreset = useScreenerStore((s) => s.applyPreset)
  const setQuotes = useScreenerStore((s) => s.setQuotes)
  const removeCondition = useScreenerStore((s) => s.removeCondition)

  const quoteKey = screen.quotes.join(',')
  const quoteIndex = QUOTE_CHOICES.findIndex((c) => c.quotes.join(',') === quoteKey)

  return (
    <section className={styles.bar} aria-label="Screen settings">
      <div className={styles.presets}>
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
      </div>

      <div className={styles.controls}>
        <label className={styles.field}>
          <span className="visually-hidden">Quote asset</span>
          <select
            value={quoteIndex}
            onChange={(e) => {
              const choice = QUOTE_CHOICES[Number(e.target.value)]
              if (choice) setQuotes(choice.quotes)
            }}
          >
            {quoteIndex === -1 && <option value={-1}>Custom quotes</option>}
            {QUOTE_CHOICES.map((choice, i) => (
              <option key={choice.label} value={i}>
                {choice.label}
              </option>
            ))}
          </select>
        </label>

        <ul className={styles.chips} aria-label="Active filters">
          {screen.conditions.map((condition, i) => {
            const text = describeCondition(condition)
            return (
              // Conditions have no id; position is their identity.
              // biome-ignore lint/suspicious/noArrayIndexKey: see above
              <li key={i} className={styles.chip}>
                {text}
                <button
                  type="button"
                  className={styles.chipRemove}
                  aria-label={`Remove filter ${text}`}
                  onClick={() => removeCondition(i)}
                >
                  ×
                </button>
              </li>
            )
          })}
        </ul>

        {screen.conditions.length < MAX_CONDITIONS && <AddCondition />}
      </div>
    </section>
  )
}

function AddCondition() {
  const addCondition = useScreenerStore((s) => s.addCondition)
  const [field, setField] = useState<Field>('rsi14')
  const [op, setOp] = useState<Op>('lt')
  const [a, setA] = useState('')
  const [b, setB] = useState('')
  const firstInput = useRef<HTMLSelectElement>(null)

  // "/" jumps to the filter form, like search boxes on many sites.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      const typing = target?.closest('input, select, textarea')
      if (e.key === '/' && !typing) {
        e.preventDefault()
        firstInput.current?.focus()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const rule = makeRule(op, a, b)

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
        <select ref={firstInput} value={field} onChange={(e) => setField(e.target.value as Field)}>
          {FIELDS.map((f) => (
            <option key={f.field} value={f.field}>
              {f.label}
            </option>
          ))}
        </select>
      </label>
      <label className={styles.field}>
        <span className="visually-hidden">Operator</span>
        <select value={op} onChange={(e) => setOp(e.target.value as Op)}>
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
          className={styles.number}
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
            className={styles.number}
            inputMode="decimal"
            placeholder="to"
            value={b}
            onChange={(e) => setB(e.target.value)}
          />
        </label>
      )}
      <button type="submit" className={styles.addButton} disabled={!rule}>
        Add filter
      </button>
    </form>
  )
}
