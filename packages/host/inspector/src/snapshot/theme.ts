// The snapshot page's theme, which a capture can switch in place (`useSnapshotTheme`).
import {useEffect, useState} from 'react'
import type {SnapshotSettings} from './settings.js'

type Theme = SnapshotSettings['colorMode']

/**
 * The event `--png` dispatches on the snapshot page's window to draw it again in another theme, its `detail` `light` or
 * `dark`, without opening it again: the document, its layout, the page's size and the view stay as they are, and only
 * the theme the page and its renderers draw with changes (renderers get it as an `environment` message, not a new
 * `init`). The page cancels the event (`preventDefault`) to say it switches, and marks itself ready again in the new
 * theme (`markSnapshot`'s `theme`).
 */
export const snapshotThemeEvent = 'projections-snapshot-theme'

/** The theme the page draws with: `initial` (the query's), until a `snapshotThemeEvent` switches it. */
export function useSnapshotTheme(initial: Theme): Theme {
  const [theme, setTheme] = useState(initial)
  useEffect(() => {
    const switchTheme = (event: Event) => {
      const next: unknown = event instanceof CustomEvent ? event.detail : undefined
      if (next !== 'light' && next !== 'dark') return
      event.preventDefault()
      setTheme(next)
    }
    addEventListener(snapshotThemeEvent, switchTheme)
    return () => removeEventListener(snapshotThemeEvent, switchTheme)
  }, [])
  return theme
}
