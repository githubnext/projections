// effect-di as the Node helper runs it: the default composition of its public library, as an extension composes it.
import {defaults, extract, type Extraction, type ExtractorContext, type Warned} from '@githubnext/projections-sdk/extractors/effect-di'

/** Read the project's Layer types and recognizable composition sites without loading its application. */
export function collectEffect(context: ExtractorContext): Promise<Warned<Extraction>> {
  return extract(context, defaults)
}
