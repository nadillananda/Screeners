import { type ReactNode, useEffect, useId, useRef, useState } from 'react'
import ui from './ui.module.css'

interface MenuProps {
  /** Renders the trigger. Spread `props` onto a button. */
  trigger: (props: {
    'aria-expanded': boolean
    'aria-controls': string
    'aria-haspopup': 'menu'
    onClick: () => void
  }) => ReactNode
  align?: 'left' | 'right'
  label: string
  children: (close: () => void) => ReactNode
}

/** A popover menu that closes on outside click, Escape or selection. */
export function Menu({ trigger, align = 'left', label, children }: MenuProps) {
  const [open, setOpen] = useState(false)
  const wrap = useRef<HTMLDivElement>(null)
  const id = useId()

  useEffect(() => {
    if (!open) return
    const onDown = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false)
    }
    window.addEventListener('pointerdown', onDown)
    window.addEventListener('keydown', onKey)
    wrap.current?.querySelector<HTMLElement>('[role^="menuitem"]')?.focus()
    return () => {
      window.removeEventListener('pointerdown', onDown)
      window.removeEventListener('keydown', onKey)
    }
  }, [open])

  return (
    <div className={ui.menuWrap} ref={wrap}>
      {trigger({
        'aria-expanded': open,
        'aria-controls': id,
        'aria-haspopup': 'menu',
        onClick: () => setOpen((v) => !v),
      })}
      {open && (
        <div id={id} role="menu" aria-label={label} className={ui.menu} data-align={align}>
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  )
}
