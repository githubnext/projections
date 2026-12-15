// `@githubnext/projections-sdk/extractors/typescript-public-api`: the typescript-public-api built-in's public library
// (its analysis, model, convention utilities, passes and default composition, ./typescript-public-api/library.ts), and
// `main`, which runs a composition as a custom extractor. Node only. The library uses the examined project's own
// `typescript`, loaded from its checkout, as the built-in does; installing `typescript` adds its types.
import {realpathSync} from 'node:fs'
import path from 'node:path'
import {patternMatches} from '@githubnext/projections-typescript-support/api'
import {
  defaults,
  emptyExtraction,
  extract,
  failureOf,
  type Api,
  type ExtractorContext,
  type Json,
  type Options,
  type Passes,
} from './typescript-public-api/library.ts'
// By its public name, kept external: an extension's own `warn()` then records into the same module, the one the runner
// preloads for an extractor it runs with `node`, or else the installed SDK's.
import {readRequest, result, warn, type Request} from '@githubnext/projections-sdk/extractor'
import {reportFailure} from './failure.ts'

export * from './typescript-public-api/library.ts'

/** The paths the definition's inputs declare: its tsconfigs and its entry points' sources and patterns. */
function declared(request: Request): string[] {
  const {tsconfig, tsconfigs, entrypoints} = request.inputs
  const paths = (value: Json | undefined): Json[] => {
    if (Array.isArray(value)) return value.flatMap(paths)
    if (typeof value === 'object' && value !== null) return Object.values(value).flatMap(paths)
    return value === undefined ? [] : [value]
  }
  return [tsconfig, tsconfigs, entrypoints].flatMap(paths).filter((value): value is string => typeof value === 'string')
}

/**
 * Whether a declared path is in the revision: a path as an anchor of the subject, and an entry point pattern
 * (`src/*.ts`) when it matches one of its files as the extractor matches it, Node's subpath patterns (every `*` the
 * same text, which may span directories), a declaration counting through the module it declares.
 */
function inRevision(request: Request, declaredPath: string): boolean {
  if (!declaredPath.includes('*')) return request.subjectExists(declaredPath)
  const pattern = path.posix.normalize(declaredPath).replace(/^\.\//u, '')
  return patternMatches(pattern, request.files()).length > 0
}

/**
 * Run a composition of typescript-public-api's passes as a custom extractor: read the request on stdin, extract, and
 * write the extraction (with its warnings) to stdout, or the failure report. `compose` gets the definition's options
 * and returns the passes; by default, the built-in's. It takes the built-in's inputs. A revision with none of the
 * declared tsconfigs, entry point sources and patterns (one before they were added) gives an empty extraction with absent
 * presence, without loading the project's compiler; the built-in also leaves out the ones a revision lacks of several,
 * and reads a group that runs out of memory one package at a time, which a composition doesn't.
 */
export async function main(compose: (options: Options) => Passes<Api> = defaults): Promise<void> {
  try {
    const request = readRequest()
    const paths = declared(request)
    // Every declared path is checked, so the anchors list each one the revision lacks.
    const found = paths.filter(file => inRevision(request, file))
    if (paths.length && !found.length) {
      const {protocolVersion: _version, ...fields} = emptyExtraction()
      result({...fields, presence: 'absent'})
      return
    }
    const {project: _project, ...repository} = request.repository
    const context: ExtractorContext = {
      extractor: 'typescript-public-api',
      input: {...request.toJSON(), repository: {...repository, root: request.root}},
      files: request.files(),
      toolchain: {checkout: realpathSync(request.checkout ?? request.root)},
    }
    const {warnings = [], ...extraction} = await extract(context, compose)
    for (const warning of warnings) warn(warning)
    const {protocolVersion: _version, ...fields} = extraction
    result({...fields, presence: 'present'})
  } catch (error) {
    // Every failure reaches the runner as a failure report, as the built-in's do: its summary, and all of it on stderr.
    await reportFailure(failureOf(error))
  }
}
