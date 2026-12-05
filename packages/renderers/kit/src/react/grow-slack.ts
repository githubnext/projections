// How much narrower a growing chip can be than at its widest: measured on the chip itself, so whatever else sets its
// width (a status tab's reserved room, a dot) is taken into account.
import {useCallback, useLayoutEffect, useRef} from 'react'

/**
 * Sets `--pk-chip-slack` on a chip whose sign grows: its width with the sign whole less its width with no sign, in one
 * synchronous layout. A chip as wide as its status tab grows by less than a sign, or not at all, so the room it keeps
 * is `min(slack, (1 - grow) × sign)` (see chips.css), never more than it gives up.
 */
function measureSlack(element: HTMLElement) {
  const {style} = element
  const grow = style.getPropertyValue('--projections-grow')
  style.setProperty('--projections-grow', '1')
  const widest = element.getBoundingClientRect().width
  style.setProperty('--projections-grow', '0')
  const least = element.getBoundingClientRect().width
  style.setProperty('--projections-grow', grow)
  style.setProperty('--pk-chip-slack', `${Math.max(0, widest - least)}px`)
}

/**
 * A callback ref for a chip whose sign grows (`growing`): it measures the chip's slack when its text changes and when a font
 * loads, never as it grows.
 */
export function useGrowSlack(growing: boolean): (element: HTMLElement | null) => void {
  const ref = useRef<HTMLElement | null>(null)
  const measured = useRef<string | null>(null)
  useLayoutEffect(() => {
    const element = ref.current
    if (!element || !growing) {
      measured.current = null
      return
    }
    if (measured.current === element.textContent) return
    measureSlack(element)
    measured.current = element.textContent
  })
  useLayoutEffect(() => {
    const element = ref.current
    if (!element || !growing) return undefined
    const fonts = element.ownerDocument.fonts as FontFaceSet | undefined
    const update = () => measureSlack(element)
    fonts?.addEventListener('loadingdone', update)
    return () => fonts?.removeEventListener('loadingdone', update)
  }, [growing])
  return useCallback((element: HTMLElement | null) => {
    ref.current = element
  }, [])
}
