// typescript-public-api as the Node helper runs it: the default composition of its public library, as an extension
// composes it.
import {
  defaults,
  extract,
  type Extraction,
  type ExtractorContext,
  type Warned,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'

/** Collect static TypeScript semantics without importing or executing repository code. */
export function collectTypeScript(context: ExtractorContext): Promise<Warned<Extraction>> {
  return extract(context, defaults)
}
