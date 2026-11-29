import { cloneElement, useEffect, useId, useState } from 'react'
import type { ReactElement } from 'react'

type TooltipProps = {
  text: string
  placement?: 'top-start' | 'top-end' | 'bottom-start' | 'bottom-end' | 'right'
  children: ReactElement<{ 'aria-describedby'?: string }>
}

export function Tooltip({ text, placement = 'top-start', children }: TooltipProps) {
  const id = useId()
  const [hovered, setHovered] = useState(false)
  const [focused, setFocused] = useState(false)
  const [dismissed, setDismissed] = useState(false)
  const visible = !dismissed && (hovered || focused)

  useEffect(() => {
    if (!visible) return
    function dismiss(event: KeyboardEvent) {
      if (event.key === 'Escape') setDismissed(true)
    }
    window.addEventListener('keydown', dismiss)
    return () => window.removeEventListener('keydown', dismiss)
  }, [visible])

  return <span className="tooltip-anchor" data-placement={placement}
    onPointerEnter={event => {
      if (event.pointerType !== 'touch') {
        setHovered(true)
        setDismissed(false)
      }
    }}
    onPointerLeave={() => setHovered(false)}
    onFocus={event => {
      setFocused(event.target.matches(':focus-visible'))
      setDismissed(false)
    }}
    onBlur={() => setFocused(false)}>
    {cloneElement(children, {
      'aria-describedby': [children.props['aria-describedby'], id].filter(Boolean).join(' '),
    })}
    <span className="tooltip" id={id} role="tooltip" hidden={!visible}>{text}</span>
  </span>
}
