// nestjs-routes as the Node helper runs it: the default composition of its public library, as an extension composes it,
// over the revision the runner gives, read through the SDK's request (from a directory, or from Git objects).
import {extraction, Request, type Diagnostic, type ExtractorRequest} from '@githubnext/projections-sdk/extractor'
import {defaults, extract, routesFailure} from '@githubnext/projections-sdk/extractors/nestjs-routes'
import {ExtractorError, type Warned} from '../../typescript-support/src/report.js'
import type {Extraction} from '../../typescript-support/src/types.js'

/**
 * `value` with each `bigint` in it (a status code past JavaScript's safe integers) as the exact number it is, which the
 * built-in's Rust side reads back as one.
 */
function exact(value: unknown): unknown {
  if (typeof value === 'bigint') return {exactNumber: value.toString()}
  else if (Array.isArray(value)) return value.map(exact)
  else if (typeof value === 'object' && value !== null) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, exact(item)]))
  else return value
}

/** Read the routes the revision's controllers declare, as the built-in does, with the warnings beside them. */
export async function collectRoutes(request: ExtractorRequest): Promise<Warned<Extraction>> {
  const warnings: Diagnostic[] = []
  try {
    const fields = await extract(new Request(request), defaults, {warn: warning => warnings.push(warning)})
    const built = exact(extraction(fields)) as Extraction
    return warnings.length ? {...built, warnings} : built
  } catch (error) {
    // A failure the built-in understands reaches the runner in its words, as the Rust built-in's did.
    const failure = routesFailure(error)
    if (!failure) throw error
    throw new ExtractorError(failure.summary, failure.first, failure.message, {cause: error})
  }
}
