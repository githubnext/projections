import {createContext, use} from 'react'
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A kind's declared words in this frame (`declaredKindNoun`): the definition's noun, else the renderer's; `undefined`
 * when neither declares one, and outside a kit renderer. The cards that count items by kind, such as a fold of items
 * removed together (`useMassFolds`), count them in it, or with none, as `kindCountText` does: the kind as written and
 * the count. A renderer that draws items under kinds of its own, other than the kinds the summary bar counts, provides
 * its words for them around what it draws, from the frame's (`useKindNoun`).
 */
export const KindNouns = createContext<(kind: string) => SummaryNoun | undefined>(() => undefined)

/**
 * The entity rows a changed relationship starts or ends at, though the row itself may be unchanged: a card grid
 * doesn't fold one into a band of unchanged cards, which would hide the change. Empty outside a kit renderer.
 */
export const TouchedRows = createContext<ReadonlySet<string>>(new Set())

/** A kind's declared words in this frame, or `undefined` (see `KindNouns`). */
export function useKindNoun(): (kind: string) => SummaryNoun | undefined {
  return use(KindNouns)
}
