// The snapshot page's color mode, which a capture can switch in place (`useSnapshotColorMode`).
import {useEffect, useState} from 'react'
import type {SnapshotSettings} from './settings.js'

type ColorMode = SnapshotSettings['colorMode']

/**
 * The event `--png` dispatches on the snapshot page's window to draw it again in another color mode, its `detail`
 * `light` or `dark`, without opening it again: the document, its layout, the page's size and the view stay as they are,
 * and only the color mode the page and its renderers draw in changes (renderers get it as an `environment` message,
 * not a new `init`). The page cancels the event (`preventDefault`) to say it switches, and marks itself ready again in
 * the new color mode (`markSnapshot`'s `colorMode`).
 */
export const snapshotColorModeEvent = 'projections-snapshot-color-mode'

/** The color mode the page draws in: `initial` (the query's), until a `snapshotColorModeEvent` switches it. */
export function useSnapshotColorMode(initial: ColorMode): ColorMode {
  const [colorMode, setColorMode] = useState(initial)
  useEffect(() => {
    const switchColorMode = (event: Event) => {
      const next: unknown = event instanceof CustomEvent ? event.detail : undefined
      if (next !== 'light' && next !== 'dark') return
      event.preventDefault()
      setColorMode(next)
    }
    addEventListener(snapshotColorModeEvent, switchColorMode)
    return () => removeEventListener(snapshotColorModeEvent, switchColorMode)
  }, [])
  return colorMode
}
