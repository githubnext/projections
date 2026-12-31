// The IDs of a neighbor group's card and link (`NeighborGroup.id`), and how the kit reads one a host kept from before
// the prefix's spelling changed.
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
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

/**
 * `client` with the IDs the host's messages name (a selection, a hover) as the kit writes them now (`currentRowId`), so
 * what reveals and pulses a host's selection finds a group card the host named under the prefix's earlier spelling.
 */
export function withCurrentRowIds(client: RendererClient): RendererClient {
  return {
    ...client,
    subscribe: listener =>
      client.subscribe(message =>
        listener('id' in message && typeof message.id === 'string' ? {...message, id: currentRowId(message.id)} : message),
      ),
  }
}
