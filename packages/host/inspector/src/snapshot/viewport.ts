// The page's viewport, as the snapshot's marker names it (see `markSnapshot`).
import {useSyncExternalStore} from 'react'

function subscribe(changed: () => void): () => void {
  window.addEventListener('resize', changed)
  return () => window.removeEventListener('resize', changed)
}

/** The page's viewport, `WIDTHxHEIGHT` in CSS px. */
export const pageViewport = () => `${window.innerWidth}x${window.innerHeight}`

/** The page's viewport (`pageViewport`), again whenever the page resizes. */
export function usePageViewport(): string {
  return useSyncExternalStore(subscribe, pageViewport, pageViewport)
}
