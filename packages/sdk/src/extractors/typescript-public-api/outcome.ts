// What typescript-public-api's runs write: the extraction of what the stages drew, with the limitations every one has,
// and its metadata, however the project was read.
import {extraction, sort, type Diagnostic, type Extraction, type Json, type Warned} from '@githubnext/projections-typescript-support/api'
import type {Api, ApiContext} from './api.ts'

/** The extraction's schema. */
export const SCHEMA = 'api/v0'
/** The ecosystem the extraction declares in its metadata. */
export const ECOSYSTEM = 'typescript'

/** What `metadata.analysis` says a checked extraction read. */
export const CHECKED_ANALYSIS = 'TypeScript checker public exports; implementation bodies and private members excluded'

/** The limitations every extraction of these entry points has, whatever it read. */
export function builtInLimitations(api: Api): string[] {
  const limitations = [
    'Format conditions (`import`, `require`) are combined; conflicting surfaces require explicit subpath entrypoints. Other conditions reaching different sources are their own entries.',
    'Declaration merging and structural types use checker-visible public shape.',
  ]
  if (api.entries.some(entry => entry.wildcard)) {
    limitations.push(
      'A wildcard subpath (`./*`) reaches every module it matches, except tests and tooling directories under its pattern, but each declaration is reported once: under a subpath of its own when one exports it, else under the wildcard subpath of the module declaring it, else under the first that re-exports it.',
    )
  }
  return limitations
}

/** The extraction of what the stages drew, with its limitations and warnings and the stages' own metadata. */
export function written(
  api: Api,
  context: ApiContext,
  limitations: string[],
  warnings: Diagnostic[],
  analysis: string,
): Warned<Extraction> {
  const entities = sort([...api.entities(), ...context.graph.entities()])
  const relationships = sort([...api.relationships(), ...context.graph.relationships()])
  // A stage's own limitations are added to the built-in's, never in place of them.
  const added = context.metadata.limitations
  const metadata: Record<string, Json> = {
    ecosystem: ECOSYSTEM,
    analysis,
    ...context.metadata,
    limitations: [...limitations, ...[added ?? []].flat()],
  }
  const result = extraction(SCHEMA, entities, relationships, metadata)
  return warnings.length ? {...result, warnings} : result
}
