// When the host's selection has reached the renderer's document, been drawn and been revealed (probe call
// `hostSelected`), its lifecycle `hostSelectionMachine`'s.
import {createActor, type Actor} from '@githubnext/projections-machine'
import {rendererProtocolVersion} from '@githubnext/projections-renderer-sdk/protocol'
import {selectionAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import {hostSelectionMachine, hostSelectionStart, type HostSelection, type HostSelectionEvent} from './host-selection-lifecycle.js'

/** Whether a message is the host's `select`, from the renderer's parent: its ID, or `undefined` for any other message. */
function selectionIn(event: MessageEvent<unknown>): string | null | undefined {
  const {data} = event
  if (event.source !== parent || typeof data !== 'object' || data === null) return undefined
  if (!('projections' in data) || data.projections !== rendererProtocolVersion) return undefined
  if (!('type' in data) || data.type !== 'select') return undefined
  return 'id' in data && typeof data.id === 'string' ? data.id : null
}

/** The item the renderer says it shows selected (`selectionAttribute`), or `undefined` while it has never said. */
function drawnSelection(): string | null | undefined {
  const value = document.querySelector(`[${selectionAttribute}]`)?.getAttribute(selectionAttribute)
  if (value === undefined || value === null) return undefined
  return value === '' ? null : value
}

/** Follows the host's `select` messages and the renderer's selection, telling `send`, until the returned cleanup runs. */
function watch(send: (event: HostSelectionEvent) => void): () => void {
  const onMessage = (event: MessageEvent<unknown>) => {
    const id = selectionIn(event)
    if (id !== undefined) send({type: 'select', id})
  }
  addEventListener('message', onMessage)
  let last: string | null | undefined
  const report = () => {
    const id = drawnSelection()
    if (id === undefined || id === last) return
    last = id
    send({type: 'drawn', id})
  }
  const observer = new MutationObserver(report)
  // Nodes added and removed too: a renderer can replace its root with one that already says what it shows.
  observer.observe(document.documentElement, {subtree: true, childList: true, attributes: true, attributeFilter: [selectionAttribute]})
  report()
  return () => {
    removeEventListener('message', onMessage)
    observer.disconnect()
  }
}

/** Sends `frame` every animation frame until the returned cleanup runs. */
function frames(send: (event: HostSelectionEvent) => void): () => void {
  let frame = requestAnimationFrame(function tick() {
    frame = requestAnimationFrame(tick)
    send({type: 'frame'})
  })
  return () => cancelAnimationFrame(frame)
}

/** The calls waiting, by number: answered or given up by the actor's effects. */
const calls = new Map<number, {resolve: () => void; reject: (error: Error) => void}>()
let nextCall = 1
let actor: Actor<HostSelection, HostSelectionEvent> | undefined

/** Starts following the host's selection in this document, for `hostSelected`; the probe calls it as it loads. */
export function watchHostSelection(): void {
  actor ??= createActor(hostSelectionMachine, {
    state: hostSelectionStart,
    effects: {
      resolve: ({wait}) => {
        calls.get(wait)?.resolve()
        calls.delete(wait)
      },
      abandon: ({wait}) => {
        calls.get(wait)?.reject(new Error('A later hostSelected call superseded this one'))
        calls.delete(wait)
      },
    },
    activities: {watch: (_watch, {send}) => watch(send), frames: (_frames, {send}) => frames(send)},
  })
  actor.start()
}

/**
 * Resolves once the host's selection of `id` (or of nothing) has reached the renderer's document, the renderer has
 * drawn it where it says what it shows selected (`selectionAttribute`), and `settleFrames` animation frames have run
 * since: the SDK reveals a selection from the host in the first. The selection travels on the renderer's window and
 * probe calls on their own port, so a call can arrive before the selection it follows. Nothing runs while it waits for
 * the selection or the renderer, and a later call supersedes it.
 */
export function hostSelected(id: string | null): Promise<void> {
  const running = actor
  if (!running) return Promise.reject(new Error('The probe follows no host selection: watchHostSelection never ran'))
  const wait = nextCall++
  const settled = new Promise<void>((resolve, reject) => {
    calls.set(wait, {resolve, reject})
  })
  running.send({type: 'wait', wait, id})
  return settled
}
