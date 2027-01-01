// The IDs of a neighbor group's card and link (`NeighborGroup.id`), and how the kit reads one a host kept from before
// the prefix's spelling changed.
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import {documentRings, type RingController} from '@githubnext/projections-renderer-sdk/rings'
import {foldPrefix} from './scope-parts.js'

/** The ID prefix of a neighbour group's card: a fold (`isFold`), so `ScopeView.expand` opens it. */
export const neighborGroupPrefix = `${foldPrefix}neighbors:`

/**
 * The prefix a neighbor group's card had through 0.15, which a host's saved selection or a focus may still name. Read
 * as `neighborGroupPrefix` until 0.17.0 (deprecations: neighbor-group-id-prefix).
 */
const earlierNeighborGroupPrefix = `${foldPrefix}neighbours:`

/**
 * Whether `id` is a neighbour group's card (`NeighborGroup.id`) or its link (the card's ID and `:link`), whatever the
 * scope: a canvas still draws a group card as one while it fades out of a view that no longer has it. An ID under the
 * prefix's earlier spelling counts too.
 */
export function isNeighborGroup(id: string): boolean {
  return id.startsWith(neighborGroupPrefix) || id.startsWith(earlierNeighborGroupPrefix)
}

/**
 * `id` as the kit writes it now: a neighbor group's card or link named with the prefix's earlier spelling
 * (`pk-fold:neighbours:`) under the current one, and any other ID as it is. A host's selection and focus are read so.
 */
export function currentRowId(id: string): string
export function currentRowId(id: string | null): string | null
export function currentRowId(id: string | undefined): string | undefined
export function currentRowId(id: string | null | undefined): string | null | undefined {
  if (typeof id !== 'string' || !id.startsWith(earlierNeighborGroupPrefix)) return id
  return `${neighborGroupPrefix}${id.slice(earlierNeighborGroupPrefix.length)}`
}

/** A host's focus with its item's ID as the kit writes it now (`currentRowId`). */
export const currentFocus = <F extends {id?: string | undefined}>(focus: F | undefined): F | undefined =>
  focus && {...focus, id: currentRowId(focus.id)}

/** A hold on the document's rings (`documentRings`), or `null` where there are none. */
type Rings = {controller: Pick<RingController, 'set'>; release: () => void} | null

/** The rings of the document the kit draws in, if it has one. */
const ownRings = (): Rings => ('window' in globalThis ? documentRings(globalThis.window) : null)

/**
 * A host's message with the ID it names as the kit writes it now (`currentRowId`). `connectRenderer` rings a selection
 * or hover as the host named it before its subscribers hear of it, so a renamed one is rung again under its current ID:
 * else the card loses its ring when the host names it a second time, since the kit's selection hasn't changed.
 */
function currentMessage(message: HostMessage, rings: Rings): HostMessage {
  if (!('id' in message) || typeof message.id !== 'string') return message
  const id = currentRowId(message.id)
  if (id === message.id) return message
  if (message.type === 'select') rings?.controller.set({selected: id})
  else if (message.type === 'hover') rings?.controller.set({hovered: id})
  return {...message, id}
}

/**
 * `client` with the IDs the host's messages name (a selection, a hover) as the kit writes them now (`currentRowId`), so
 * what reveals, pulses and rings a host's selection finds a group card the host named under the prefix's earlier
 * spelling. `rings` holds the document's rings while a subscriber listens.
 */
export function withCurrentRowIds(client: RendererClient, rings: () => Rings = ownRings): RendererClient {
  return {
    ...client,
    subscribe: listener => {
      const held = rings()
      const unsubscribe = client.subscribe(message => listener(currentMessage(message, held)))
      return () => {
        unsubscribe()
        held?.release()
      }
    },
  }
}
