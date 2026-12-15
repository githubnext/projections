// What a view is drawn for, interactive or static (`RendererEnvironment.medium`), and the UI that only acts.
import {createContext, use, type ReactNode} from 'react'
import type {RendererMedium} from './protocol.js'

/**
 * The medium the views below are drawn for: `interactive` unless a host says `static` (`RendererEnvironment.medium`).
 * The renderer kit provides it from the host's environment, and the host's own views from their projection; a renderer
 * without the kit provides `renderer.environment?.medium ?? 'interactive'` around what it draws.
 */
export const Medium = createContext<RendererMedium>('interactive')

/**
 * What the view is drawn for (`Medium`): `static` in an image or recording, where nothing can be clicked, zoomed or
 * scrolled, else `interactive`. Read it, never guess it.
 */
export function useMedium(): RendererMedium {
  return use(Medium)
}

/**
 * UI that only means something to a person who can act on it, such as Show all, an expand glyph or a menu's trigger.
 * In a static medium (`useMedium`) it draws `still`, its static form (what the control says, without the call to act on
 * it), or nothing. The choice is made as it renders, not hidden afterwards, so the layout is the medium's own. HTML and
 * SVG alike: wrap a `<g>` as readily as a `<button>`.
 */
export function Interactive({children, still = null}: {children: ReactNode; still?: ReactNode}): ReactNode {
  return useMedium() === 'static' ? still : children
}
