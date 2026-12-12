import {createContext, use} from 'react'
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import {kindNoun} from '../summary.js'

/**
 * A kind's words in this frame (`kindNoun`): the definition's noun, else the renderer's, else the host's. Outside a kit
 * renderer, the host's words. The cards that count items by kind, such as a fold of items removed together
 * (`useMassFolds`), word their kind with it. A renderer that draws items under kinds of its own, other than the kinds
 * the summary bar counts, provides its words for them around what it draws, from the frame's (`useKindNoun`).
 */
export const KindNouns = createContext<(kind: string) => SummaryNoun>(kind => kindNoun(kind))

/**
 * The entity rows a changed relationship starts or ends at, though the row itself may be unchanged: a card grid
 * doesn't fold one into a band of unchanged cards, which would hide the change. Empty outside a kit renderer.
 */
export const TouchedRows = createContext<ReadonlySet<string>>(new Set())

/** A kind's words in this frame, as the summary bar words it (see `KindNouns`). */
export function useKindNoun(): (kind: string) => SummaryNoun {
  return use(KindNouns)
}
