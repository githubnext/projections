// A pull request artifact's still image (`#root .projections-still picture`, the CLI's `--pr-artifact`) held over the
// stage while the view starts, then faded into the drawing, so the page goes from the still to the live view in one
// step: no fallback, "Starting…", "Computing…" or "Loading the … renderer…" in between, and no jump. The page's own
// stylesheet places it (`.projections-placeholder`); this moves it to the stage's box and lets it go.
import {stillFadeMs, stillHoldMs} from '../constants.js'

/** The stage's renderer has drawn, or won't: `data-renderer-status` other than `loading` (`RendererStatus`). */
const settled = (status: string | null) => status !== null && status !== 'loading'

/**
 * Takes the still out of `root`'s fallback (which a running page never shows) and holds it over the stage until the
 * renderer has drawn, or at most `stillHoldMs`, then fades it out over `stillFadeMs`. Does nothing without one.
 */
export function holdStill(root: HTMLElement): void {
  const fallback = root.querySelector('.projections-still')
  const still = fallback?.querySelector('picture')
  fallback?.remove()
  if (!still) return
  const layer = document.createElement('div')
  layer.className = 'projections-placeholder'
  layer.setAttribute('aria-hidden', 'true')
  layer.append(still)
  document.body.append(layer)
  let placed = ''
  const place = () => {
    const stage = document.querySelector('.ph-workspace')
    if (!stage) return
    const box = stage.getBoundingClientRect()
    const at = `${box.left},${box.top},${box.width},${box.height}`
    if (at === placed) return
    placed = at
    layer.dataset.placed = ''
    Object.assign(layer.style, {left: `${box.left}px`, top: `${box.top}px`, width: `${box.width}px`, height: `${box.height}px`})
  }
  // Fades it into the drawing under it, once: a frame after the renderer says it drew, so the drawing is on screen.
  const fade = () => {
    requestAnimationFrame(() => {
      layer.dataset.leaving = ''
      setTimeout(() => layer.remove(), stillFadeMs)
    })
  }
  const holding = new AbortController()
  const leave = () => {
    if (holding.signal.aborted) return
    holding.abort()
    fade()
  }
  const watch = new MutationObserver(() => {
    place()
    if (settled(document.querySelector('.ph')?.getAttribute('data-renderer-status') ?? null)) leave()
  })
  holding.signal.addEventListener('abort', () => watch.disconnect())
  watch.observe(root, {subtree: true, childList: true, attributes: true, attributeFilter: ['data-renderer-status', 'class', 'style']})
  const hold = setTimeout(leave, stillHoldMs)
  holding.signal.addEventListener('abort', () => clearTimeout(hold))
}
