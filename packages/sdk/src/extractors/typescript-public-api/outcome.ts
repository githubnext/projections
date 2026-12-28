// What typescript-public-api's runs write: the extraction of what the stages drew, with the limitations every one has,
// and its metadata, however the project was read.
import {extraction, sort, type Diagnostic, type Extraction, type Json, type Warned} from '@githubnext/projections-typescript-support/api'
import type {Api, ApiContext} from './api.ts'
import {ANALYSIS} from './analysis.ts'
import {AMBIENT_FACT, ambientLimitation, ambientMetadata, missingAmbient} from './ambient.ts'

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

/**
 * Write the facts `note` recorded about each drawn entity into its `contract.native` (`facts`, by its ID), beside what
 * it has.
 */
export function withNative(api: Api, facts: ReadonlyMap<string, Readonly<Record<string, Json>>>): void {
  const drawn = new Map(api.entities().map(entity => [entity.id, entity]))
  for (const [id, recorded] of facts) {
    const entity = drawn.get(id)
    const contract = entity?.data?.contract
    if (!entity || typeof contract !== 'object' || contract === null || Array.isArray(contract)) continue
    const own = (contract as Record<string, Json>).native
    const nativeFacts = typeof own === 'object' && own !== null && !Array.isArray(own) ? own : {}
    entity.data = {...entity.data, contract: {...contract, native: {...nativeFacts, ...recorded}}}
  }
}

/**
 * The extraction of what the stages drew, with its limitations and warnings and the stages' own metadata, and the facts
 * `note` recorded. A syntax-first extraction says so in `metadata.analysisMode` (a checked one leaves it out, as one from
 * before it was recorded does), and one whose programs lack ambient declarations lists them (`metadata.missingAmbient`).
 */
export function written(
  api: Api,
  context: ApiContext,
  limitations: string[],
  warnings: Diagnostic[],
  analysis: string,
): Warned<Extraction> {
  withNative(api, api.noted())
  const missing = missingAmbient(api)
  if (missing.length) {
    const reached = [...api.noted().values()].filter(facts => facts[AMBIENT_FACT] !== undefined).length
    limitations.push(ambientLimitation(missing, reached))
  }
  const entities = sort([...api.entities(), ...context.graph.entities()])
  const relationships = sort([...api.relationships(), ...context.graph.relationships()])
  // A stage's own limitations are added to the built-in's, never in place of them.
  const added = context.metadata.limitations
  const metadata: Record<string, Json> = {
    ecosystem: ECOSYSTEM,
    analysis,
    ...(api.analysis.mode === ANALYSIS.syntaxFirst ? {analysisMode: ANALYSIS.syntaxFirst} : {}),
    ...ambientMetadata(missing),
    ...context.metadata,
    limitations: [...limitations, ...[added ?? []].flat()],
  }
  const result = extraction(SCHEMA, entities, relationships, metadata)
  if (warnings.length) return {...result, warnings}
  else return result
}
