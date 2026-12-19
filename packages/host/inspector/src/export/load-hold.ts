// An exported page holds its `load` event until the view has drawn (`load-hold-lifecycle.ts`), so a tool that captures
// the page once it has loaded sees the projection, not "Starting the shared engine…": Chrome's `--headless`
// `--screenshot`, `--print-to-pdf` and `--dump-dom` capture at `load` (or once a virtual time budget is spent, which runs
// ahead of the engine's Worker), while the view starts after it, as the Worker compiles the engine. A page that is
// framed doesn't hold: a framing page speaks the embedding bridge from its frame's `load`, and would theme it late.
import {createActor} from '@githubnext/projections-machine'
import {loadHoldMachine} from './load-hold-lifecycle.js'

/** The stage's renderer has drawn, or won't: `data-renderer-status` other than `loading` (`RendererStatus`). */
const drawn = (status: string | null | undefined) => status !== null && status !== undefined && status !== 'loading'

/** Whether the view has drawn, or startup couldn't continue (`data-projections-stage="failed"`, see `mount.tsx`). */
function settled(document: Document): boolean {
  return (
    document.documentElement.dataset.projectionsStage === 'failed' ||
    drawn(document.querySelector('.ph')?.getAttribute('data-renderer-status'))
  )
}

/** A document whose `load` event waits on a frame that is still loading: an empty one, opened and not yet closed. */
function holdingFrame(document: Document): HTMLIFrameElement | undefined {
  const frame = document.createElement('iframe')
  frame.hidden = true
  frame.tabIndex = -1
  frame.setAttribute('aria-hidden', 'true')
  frame.title = 'Holds the page loading until the projection has drawn'
  document.body.append(frame)
  const held = frame.contentDocument
  if (!held) {
    frame.remove()
    return undefined
  }
  held.open()
  return frame
}

/**
 * Holds `win`'s `load` event until the view in its document has drawn or failed, or at most `loadHoldMs`. Returns what
 * says startup couldn't continue some other way (the page couldn't read its data), so the hold lets go at once. Does
 * nothing in a framed page, or one that has already loaded.
 */
export function holdLoad(win: Window): () => void {
  const document = win.document
  if (win.parent !== win || document.readyState === 'complete') return () => undefined
  const frame = holdingFrame(document)
  if (!frame) return () => undefined
  const actor = createActor(loadHoldMachine, {
    state: {kind: 'holding'},
    effects: {
      release: () => {
        frame.contentDocument?.close()
        frame.remove()
      },
    },
    activities: {
      watch: (_activity, {send}) => {
        const check = () => {
          if (settled(document)) send({type: 'settled'})
        }
        const watch = new MutationObserver(check)
        watch.observe(document.documentElement, {
          subtree: true,
          childList: true,
          attributes: true,
          attributeFilter: ['data-renderer-status', 'data-projections-stage'],
        })
        check()
        return () => watch.disconnect()
      },
    },
  })
  actor.start()
  return () => actor.send({type: 'settled'})
}
