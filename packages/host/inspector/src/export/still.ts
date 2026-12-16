// A pull request artifact's still image (`#root .projections-still picture`, the CLI's `--pr-artifact`) held over the
// stage while the view starts, then faded into the drawing, so the page goes from the still to the live view in one
// step: no fallback, "Starting…", "Computing…" or "Loading the … renderer…" in between, and no jump. It shows only once
// it is on the stage's box as the view lays it out (`.projections-placeholder[data-placed]`), since the bands above the
// stage (notices, which wrap) can't be known before; this places it there and lets it go.
import {createActor} from '@githubnext/projections-machine'
import {stillMachine} from './still-lifecycle.js'

/** The stage's renderer has drawn, or won't: `data-renderer-status` other than `loading` (`RendererStatus`). */
const settled = (status: string | null) => status !== null && status !== 'loading'

/**
 * Takes the still out of `root`'s fallback (which a running page never shows) and holds it over the stage until the
 * renderer has drawn, or at most `stillHoldMs`, then fades it out over `stillFadeMs` (`stillMachine`). Does nothing
 * without one.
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
  createActor(stillMachine, {
    state: {kind: 'holding'},
    effects: {
      fade: () => {
        layer.dataset.leaving = ''
      },
      remove: () => layer.remove(),
    },
    activities: {
      // Places the still on the stage as the view lays out, and says when the renderer has drawn.
      watch: (_activity, {send}) => {
        const watch = new MutationObserver(() => {
          place()
          if (settled(document.querySelector('.ph')?.getAttribute('data-renderer-status') ?? null)) send({type: 'drawn'})
        })
        watch.observe(root, {subtree: true, childList: true, attributes: true, attributeFilter: ['data-renderer-status', 'class', 'style']})
        return () => watch.disconnect()
      },
      frame: (_activity, {send}) => {
        const frame = requestAnimationFrame(() => send({type: 'painted'}))
        return () => cancelAnimationFrame(frame)
      },
    },
  }).start()
}
