// effect-di as the Node helper runs it: the default composition of its public library, as an extension composes it.
import {
  analyze,
  defaults,
  effectOptions,
  run,
  type Extraction,
  type ExtractorContext,
  type Warned,
} from '@githubnext/projections-sdk/extractors/effect-di'

/** Read the project's Layer types and recognizable composition sites without loading its application. */
export async function collectEffect(context: ExtractorContext): Promise<Warned<Extraction>> {
  const options = effectOptions(context)
  return run(await analyze(context, options), defaults(options))
}
