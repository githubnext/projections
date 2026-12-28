// The extraction of what typescript-public-api's stages drew, judged by how it was read: checked, any error that
// reaches the API fails it; syntax first, `localized` marks it instead.
import path from 'node:path'
import {
  analysisFailure,
  ignoredTypes,
  ignoredWarning,
  native,
  slash,
  toleratedErrors,
  toleratedErrorsText,
  toleratedWarning,
  type Diagnostic,
  type Extraction,
  type Warned,
} from '@githubnext/projections-typescript-support/api'
import type {Api, ApiContext} from './api.ts'
import {ANALYSIS} from './analysis.ts'
import {noteClosures} from './closures.ts'
import {builtInLimitations, CHECKED_ANALYSIS, written} from './outcome.ts'
import {localized} from './syntax-first.ts'

/**
 * The extraction of what the stages drew, judged against the programs' errors: one in a file that declares the API, a
 * type it names or an entry point, a configuration or global error, or an unresolved type in it, fails the extraction,
 * since its types may be wrong; any other error is recorded as a limitation, as it doesn't reach them. Syntax first,
 * judged by `localized` instead.
 */
export function judged(api: Api, context: ApiContext): Warned<Extraction> {
  noteClosures(api)
  if (api.analysis.mode === ANALYSIS.syntaxFirst) return localized(api, context)
  const {project, scoped} = api.analysis
  const drawn = api.entities()
  const relative = (file: string): string => slash(path.relative(project.root, native(file)))
  // An entry point whose every export a stage left out declares none of the API.
  const kept = new Set(api.exports.map(item => item.entry))
  const declaring = new Set([
    ...api.entries.filter(entry => kept.has(entry) || !api.listed.has(entry)).map(entry => relative(entry.file)),
    ...drawn.flatMap(entity => (entity.evidence ?? []).map(item => item.source)),
    ...[...api.named()].map(relative),
  ])
  // A configuration, options or global error can change every type, so it is the API's too.
  const inApi = (diagnostic: (typeof project.errors)[number]): boolean =>
    diagnostic.file === undefined || diagnostic.file.fileName.endsWith('.json') || declaring.has(relative(diagnostic.file.fileName))
  const fatal = project.errors.filter(inApi)
  const unresolved = api.unresolved()
  if (unresolved.length || fatal.length) {
    throw analysisFailure(project, [...fatal, ...project.errors.filter(error => !inApi(error))], scoped, unresolved, fatal)
  }
  const limitations = builtInLimitations(api)
  const warnings: Diagnostic[] = []
  // A type the compiler accepts unresolved, as an optional dependency's, is extracted by name, with what that misses.
  const ignored = api.ignored()
  if (ignored.length) {
    limitations.push(ignoredTypes(project.root, ignored))
    warnings.push(ignoredWarning(project.root, ignored))
  }
  if (project.errors.length) {
    // The run's log has TypeScript's messages; what may be shared names only where each error is and its code.
    process.stderr.write(`Warning: ${toleratedErrorsText(project.root, project.errors)}\n`)
    limitations.push(toleratedErrors(project.root, project.errors))
    warnings.push(toleratedWarning(project.root, project.errors))
  }
  return written(api, context, limitations, warnings, CHECKED_ANALYSIS)
}
