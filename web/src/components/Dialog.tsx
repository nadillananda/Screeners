import { type ReactNode, useEffect, useId, useRef } from 'react'
import { icons } from './icons'
import ui from './ui.module.css'

interface DialogProps {
  title: string
  onClose: () => void
  children: ReactNode
}

/** Modal dialog: traps nothing fancy, but focuses itself, closes on Escape or backdrop, and restores focus. */
export function Dialog({ title, onClose, children }: DialogProps) {
  const ref = useRef<HTMLDivElement>(null)
  const titleId = useId()

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null
    // An element marked `data-autofocus` wins over the first control.
    const box = ref.current
    const first =
      box?.querySelector<HTMLElement>('[data-autofocus]') ??
      box?.querySelector<HTMLElement>('input, button, select')
    first?.focus()
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation()
        onClose()
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('keydown', onKey, true)
      previous?.focus()
    }
  }, [onClose])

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
