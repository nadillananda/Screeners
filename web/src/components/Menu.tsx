import { type CSSProperties, type ReactNode, useEffect, useId, useRef, useState } from 'react'
import ui from './ui.module.css'

interface MenuProps {
  /** Renders the trigger. Spread `props` onto a button. */
  trigger: (props: {
    'aria-expanded': boolean
    'aria-controls': string
    'aria-haspopup': 'menu'
    onClick: () => void
  }) => ReactNode
  /** `side` opens beside the trigger (below it on narrow screens), fixed to
   * the viewport so a scrolling toolbar cannot clip it. */
  align?: 'left' | 'right' | 'side'
  label: string
  children: (close: () => void) => ReactNode
}

/** A popover menu that closes on outside click, Escape or selection. */
export function Menu({ trigger, align = 'left', label, children }: MenuProps) {
  const [open, setOpen] = useState(false)
  const [place, setPlace] = useState<CSSProperties | undefined>(undefined)
  const wrap = useRef<HTMLDivElement>(null)
  const id = useId()

  const toggle = () => {
    if (!open && align === 'side' && wrap.current) {
      const r = wrap.current.getBoundingClientRect()
      const narrow = window.innerWidth < 720
      setPlace(
        narrow
          ? {
              position: 'fixed',
              left: Math.min(r.left, window.innerWidth - 248),
              top: r.bottom + 4,
            }
          : {
              position: 'fixed',
              left: r.right + 6,
              top: Math.max(8, Math.min(r.top, window.innerHeight - 360)),
            },
      )
    }
    setOpen((v) => !v)
  }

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
        onClick: toggle,
      })}
      {open && (
        <div
          id={id}
          role="menu"
          aria-label={label}
          className={ui.menu}
          data-align={align}
          style={align === 'side' ? place : undefined}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  )
}
