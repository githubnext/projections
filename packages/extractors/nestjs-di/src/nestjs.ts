// nestjs-di as the Node helper runs it: the default composition of its public library, as an extension composes it.
import {defaults, extract, type Extraction, type ExtractorContext} from '@githubnext/projections-sdk/extractors/nestjs-di'

/** Load the application, compose its container in NestJS preview mode, and draw it as the built-in does. */
export function collectNest(context: ExtractorContext): Promise<Extraction> {
  return extract(context, defaults)
}
