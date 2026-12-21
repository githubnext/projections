// How a kit renderer splits its passages into sentences (`useSentenceSplitter`): a component's own `sentenceSplitter`,
// else the nearest `SentenceSplitterProvider`'s, else `mountRenderer`'s, else the SDK's own rules.
import {createContext, use, type ReactNode} from 'react'
import type {SentenceSplitter} from '@githubnext/projections-renderer-sdk/presentation'

/** The splitter for passages here: the nearest provider's, or the one the renderer was mounted with. */
const SentenceSplitterContext = createContext<SentenceSplitter | undefined>(undefined)

/**
 * Splits the passages drawn inside it (`PassageDiff`, and any component that reads `useSentenceSplitter`) with
 * `splitter`, such as `nlcstSplitter(ParseEnglish)`, unless a component is given its own. For the whole renderer, pass
 * it to `mountRenderer` as `sentenceSplitter` instead. Without a `splitter`, the splitter around it holds.
 */
export function SentenceSplitterProvider({splitter, children}: {splitter?: SentenceSplitter | undefined; children?: ReactNode}) {
  const outer = use(SentenceSplitterContext)
  return <SentenceSplitterContext value={splitter ?? outer}>{children}</SentenceSplitterContext>
}

/**
 * The sentence splitter for a passage drawn here: `own` (a component's `sentenceSplitter` prop) when given, else the
 * nearest `SentenceSplitterProvider`'s, else the one passed to `mountRenderer`, else `undefined`, for the SDK's own
 * rules (`sentenceTokens`). Pass it to `sentenceTokens` or `passageDiff` when splitting passages of your own.
 */
export function useSentenceSplitter(own?: SentenceSplitter): SentenceSplitter | undefined {
  const around = use(SentenceSplitterContext)
  return own ?? around
}
