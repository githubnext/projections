import type {SummaryFactContext, SummaryFactItem, SummaryNouns, ComparisonModel} from '@githubnext/projections-renderer-kit'
import type {DependencyInjectionExtraction} from '@githubnext/projections-schemas'
import {diFacts} from './facts.js'
import {declaredNouns} from './declared-nouns.js'

/**
 * The summary bar's words: services, their registrations and implementations, modules, and the links a card draws
 * (dependencies, runtime resolutions and aliases). A `registration` relationship, `implements`, `provides` and
 * `imports` fold a service's parts into its card, so they are structure, not figures; without leaving the
 * `registration` relationship out, the entity and relationship kinds of that name would be one figure counted twice.
 */
export const dependencyInjectionNouns: SummaryNouns = declaredNouns

/** The summary bar's facts: units whose lifetime, service type, implementation or registration count changed, and renames. */
export function dependencyInjectionFacts({model}: SummaryFactContext): SummaryFactItem[] {
  return diFacts(model as ComparisonModel<DependencyInjectionExtraction>)
}
