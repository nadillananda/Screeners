import { type ReactNode, useEffect, useId, useRef } from 'react'
import { icons } from './icons'
import ui from './ui.module.css'

interface DialogProps {
  title: string
  onClose: () => void
  children: ReactNode
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

/** Open dialogs, newest last. Only the newest one handles keys. */
const open: HTMLElement[] = []

function focusables(box: HTMLElement): HTMLElement[] {
  return [...box.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (el) => el.getClientRects().length > 0,
  )
}

/**
 * Modal dialog. It focuses its first control (or one marked
 * `data-autofocus`), keeps Tab and Shift+Tab inside, closes on Escape or a
 * click on the backdrop, and gives focus back to whatever had it before.
 */
export function Dialog({ title, onClose, children }: DialogProps) {
  const ref = useRef<HTMLDivElement>(null)
  const titleId = useId()
  // Callers often pass a new function each render; the effect below must
  // not re-run for that, or focus would jump back to the first control.
  const close = useRef(onClose)
  close.current = onClose

  useEffect(() => {
    const box = ref.current
    if (!box) return
    const previous = document.activeElement as HTMLElement | null
    open.push(box)
    const first = box.querySelector<HTMLElement>('[data-autofocus]') ?? focusables(box)[0]
    first?.focus()

    const onKey = (e: KeyboardEvent) => {
      if (open[open.length - 1] !== box) return
      if (e.key === 'Escape') {
        e.stopPropagation()
        close.current()
        return
      }
      if (e.key !== 'Tab') return
      const items = focusables(box)
      const head = items[0]
      const tail = items[items.length - 1]
      if (!head || !tail) {
        e.preventDefault()
        return
      }
      const active = document.activeElement
      const inside = active instanceof Node && box.contains(active)
      if (e.shiftKey && (active === head || !inside)) {
        e.preventDefault()
        tail.focus()
      } else if (!e.shiftKey && (active === tail || !inside)) {
        e.preventDefault()
        head.focus()
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('keydown', onKey, true)
      open.splice(open.indexOf(box), 1)
      previous?.focus()
    }
  }, [])

  return (
    <div
      className={ui.backdrop}
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className={ui.dialog}
      >
        <div className={ui.dialogHead}>
          <h2 id={titleId}>{title}</h2>
          <button type="button" className={ui.iconButton} aria-label="Close" onClick={onClose}>
            {icons.close}
          </button>
        </div>
        <div className={ui.dialogBody}>{children}</div>
      </div>
    </div>
  )
}
