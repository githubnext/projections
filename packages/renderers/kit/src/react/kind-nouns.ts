import {createContext, use, useCallback} from 'react'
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

/**
 * The words the definition declares for its kinds (`presentation.kinds.<kind>.noun`), apart from the renderer's own:
 * `undefined` for a kind it declares none for, and outside a kit renderer.
 */
export const DefinedKindNouns = createContext<(kind: string) => SummaryNoun | undefined>(() => undefined)

/**
 * The phrases the definition declares for its kinds' data fields (`presentation.kinds.<kind>.fields.<field>.phrase`,
 * `declaredFieldPhrase`): `undefined` for a field it declares none for, and outside a kit renderer. The graph canvas
 * reads a relationship's changed field with it on the card the relationship points to (`relationshipFieldLines`).
 */
export const DefinedFieldPhrases = createContext<(kind: string, field: string) => string | undefined>(() => undefined)

/**
 * A kind's word on a card's kind line and a boundary's heading, in this order: the definition's declared singular
 * (`presentation.kinds.<kind>.noun.singular`), exactly as declared; else the renderer's own word (`builtIn`, such as
 * the graph renderers' `kindLabels`); else `undefined`, and the kind line shows the kind as written
 * (`entityKindLine`). The same order as counts and folds take (`declaredKindNoun`): the definition first. Never
 * derived.
 */
export function useKindLabel(builtIn?: (kind: string) => string | undefined): (kind: string) => string | undefined {
  const defined = use(DefinedKindNouns)
  return useCallback((kind: string) => defined(kind)?.singular ?? builtIn?.(kind), [defined, builtIn])
}
