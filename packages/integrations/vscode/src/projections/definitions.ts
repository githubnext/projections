/*
 * The side bar's model of a repository's projections, from its backend (`GET /api/definitions`, `GET /api/explore`),
 * and what each row says: its kind icon, its status, its parts. Nothing here imports VS Code, so it is unit tested on
 * its own (its modules import each other with `.ts` specifiers, which Node loads from source); `sidebar.ts` shows it
 * in tree views, Problems and projection tabs.
 */

import type {Definition} from '@githubnext/projections-schemas'
import {decodeRunnerResponse, type Definitions, type ExploreCandidate} from '@githubnext/projections-schemas/runner'

export type {Definition, InvalidDefinition} from '@githubnext/projections-schemas'
export type {DefinitionPolicy} from '@githubnext/projections-schemas/runner'

/** `GET /api/definitions?ref=…`, as the side bar uses it: `setup` when the repository defines no projections yet. */
export type DefinitionList = Pick<Definitions, 'definitions' | 'policies' | 'invalid' | 'executionAuthorized'> & {setup: boolean}

/**
 * An explore candidate as the side bar offers it: `extractor` only when it isn't the candidate's ID, the `inputs` its
 * trial definition sets, and `adopted` only when a projection already adopts it.
 */
export type Proposal = Pick<ExploreCandidate, 'id' | 'title' | 'description' | 'renderer' | 'requiresTrust' | 'basis'> & {
  extractor?: string
  inputs?: Definition['inputs']
  adopted?: string
}

export const record = (value: unknown): Record<string, unknown> | undefined =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : undefined

const titleOrder = new Intl.Collator(undefined, {sensitivity: 'base', numeric: true})

/** Two strings in UTF-16 code-unit order: the last tie-break, so the order never depends on the locale. */
function codeUnitOrder(a: string, b: string): number {
  if (a < b) return -1
  return a > b ? 1 : 0
}

/**
 * Items in the order the extension lists projections: alphabetically by the title shown (locale-aware, ignoring case
 * and accents, numbers by value), then by ID, so rows read in order whatever their files are named.
 */
export function byTitle<T>(items: readonly T[], title: (item: T) => string, id: (item: T) => string): T[] {
  return items.toSorted((a, b) => titleOrder.compare(title(a), title(b)) || titleOrder.compare(id(a), id(b)) || codeUnitOrder(id(a), id(b)))
}

/** Reads `GET /api/definitions`' body, decoded by its schema. */
export function parseDefinitions(body: unknown): DefinitionList {
  const {definitions, policies, invalid, executionAuthorized, setup} = decodeRunnerResponse('definitions', body)
  return {definitions, policies, invalid, executionAuthorized, setup: setup !== undefined}
}

/** Reads `GET /api/explore`'s candidates, decoded by its schema. */
export function parseCandidates(body: unknown): Proposal[] {
  return decodeRunnerResponse('explore', body).candidates.map(candidate => ({
    id: candidate.id,
    ...(candidate.extractor === candidate.id ? {} : {extractor: candidate.extractor}),
    ...(candidate.definition.inputs ? {inputs: candidate.definition.inputs} : {}),
    title: candidate.title,
    description: candidate.description,
    renderer: candidate.renderer,
    requiresTrust: candidate.requiresTrust,
    ...(candidate.adopted === null ? {} : {adopted: candidate.adopted}),
    basis: candidate.basis,
  }))
}

/** Why a candidate applies: how many tracked files match the pattern its extractor detects. */
export function candidateReason(candidate: Proposal): string {
  const files = `${candidate.basis.count} ${candidate.basis.count === 1 ? 'file' : 'files'}`
  return candidate.basis.pattern ? `${files} match ${candidate.basis.pattern}` : files
}
