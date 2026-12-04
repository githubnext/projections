import {createContext, use} from 'react'
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import {kindNoun} from '../summary.js'

/**
 * A kind's words in this frame (`kindNoun`): the definition's noun, else the renderer's, else the host's. Outside a kit
 * renderer, the host's words.
 */
export const KindNouns = createContext<(kind: string) => SummaryNoun>(kind => kindNoun(kind))

/** A kind's words in this frame, as the summary bar words it (see `KindNouns`). */
export function useKindNoun(): (kind: string) => SummaryNoun {
  return use(KindNouns)
}
