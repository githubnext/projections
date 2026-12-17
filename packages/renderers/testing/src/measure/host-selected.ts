// When the host's selection has reached the renderer's document and been revealed (probe call `hostSelected`).
import {rendererProtocolVersion} from '@githubnext/projections-renderer-sdk/protocol'
import {settle} from './interaction.js'

/** The item the host last selected in this document, as its `select` messages say; `null` before any. */
let hostSelection: string | null = null

/** Whether a message is the host's `select`, from the renderer's parent: its ID, or `undefined` for any other message. */
function selectionIn(event: MessageEvent<unknown>): string | null | undefined {
  const {data} = event
  if (event.source !== parent || typeof data !== 'object' || data === null) return undefined
  if (!('projections' in data) || data.projections !== rendererProtocolVersion) return undefined
  if (!('type' in data) || data.type !== 'select') return undefined
  return 'id' in data && typeof data.id === 'string' ? data.id : null
}

/** Follows the host's `select` messages to this document, for `hostSelected`; the probe calls it as it loads. */
export function watchHostSelection(): void {
  addEventListener('message', (event: MessageEvent<unknown>) => {
    const id = selectionIn(event)
    if (id !== undefined) hostSelection = id
  })
}

/** The latest selection the host sent, read afresh each frame. */
const selected = () => hostSelection

const nextFrame = () =>
  new Promise(resolve => {
    requestAnimationFrame(resolve)
  })

/**
 * Resolves once the host's selection of `id` (or of nothing) has reached the renderer's document and two frames after
 * it have run (probe call `hostSelected`): the SDK reveals a selection from the host in the first animation frame after
 * it arrives. The selection travels on the renderer's window and probe calls on their own port, so a call can arrive
 * before the selection it follows; it waits a frame at a time until the selection has come.
 */
export async function hostSelected(id: string | null): Promise<void> {
  while (selected() !== id) await nextFrame()
  await settle()
}
