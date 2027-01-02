import type {PlaybackFrame} from '@githubnext/projections-host'
import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'
import type {SnapshotFailure} from './readiness.js'

export {quiet} from '../constants.js'

/**
 * Sets the marker `projections snapshot` waits for, with the failure's message, or the playback turn (see
 * `SnapshotSettings.turnFrameMs`) when it was asked for. Ready, it names the page's `viewport` (`WIDTHxHEIGHT`, CSS px)
 * its frames were painted for, so a capture that resized the page waits for the marker of its new size rather than
 * taking the one from before; the `colorMode` it was painted in (`data-projections-snapshot-color-mode`), so a capture
 * that switched it (`snapshotColorModeEvent`) waits for the marker of the new one; the recording's `step` it was painted for
 * (`data-projections-snapshot-step`), so a recording that stepped the playback in place (`snapshotPlaybackEvent`)
 * waits for the marker of the new sample; and how much the picture draws (`snapshotDrawn`) when its renderer says, as
 * `{"items", "changes"}` in `data-projections-snapshot-drawn`, with `"focused"` when the renderers say whether they
 * opened on the item the snapshot's `--entity` names.
 */
export function markSnapshot(
  state: 'ready' | 'failed' | undefined,
  message?: string,
  turn?: readonly PlaybackFrame[],
  viewport?: string,
  drawn?: DrawnSize,
  colorMode?: 'light' | 'dark',
  step?: string,
): void {
  const data = document.documentElement.dataset
  delete data.projectionsSnapshotFailure
  if (state === 'ready' && viewport) data.projectionsSnapshotViewport = viewport
  else delete data.projectionsSnapshotViewport
  if (state === 'ready' && colorMode) data.projectionsSnapshotColorMode = colorMode
  else delete data.projectionsSnapshotColorMode
  if (state === 'ready' && step) data.projectionsSnapshotStep = step
  else delete data.projectionsSnapshotStep
  if (drawn) data.projectionsSnapshotDrawn = JSON.stringify({items: drawn.items, changes: drawn.changes, focused: drawn.focused})
  else delete data.projectionsSnapshotDrawn
  if (turn) data.projectionsSnapshotTurn = JSON.stringify(turn)
  else delete data.projectionsSnapshotTurn
  if (state) data.projectionsSnapshot = state
  else delete data.projectionsSnapshot
  if (message) data.projectionsSnapshotError = message
  else delete data.projectionsSnapshotError
}

/**
 * Marks the snapshot failed with `failure`'s message and, when it has one, its kind
 * (`data-projections-snapshot-failure`), which a capture branches on rather than the message's words.
 */
export function markFailure({failure, kind}: SnapshotFailure): void {
  markSnapshot('failed', failure)
  if (kind) document.documentElement.dataset.projectionsSnapshotFailure = kind
}

/** Says what a snapshot that isn't ready yet waits for (see `snapshotWaiting`), or nothing. */
export function markWaiting(reason: string | undefined): void {
  const data = document.documentElement.dataset
  if (reason) data.projectionsSnapshotWaiting = reason
  else delete data.projectionsSnapshotWaiting
}

export const frames = (count: number) =>
  new Promise<void>(resolve => {
    const next = (left: number) =>
      left
        ? requestAnimationFrame(() => {
            next(left - 1)
          })
        : resolve()
    next(count)
  })
