// What a choice shows: the pair it resolves to, why a choice doesn't apply here, and the choice a pair is. The CLI
// decides all of it (`GET /api/view`: the choice the folder opens on, and every choice it offers with whether it
// applies); this only looks its answer up. Like the rest of `choices/`, nothing here imports VS Code.

import type {ViewChoiceListing} from '@githubnext/projections-schemas/runner'
import {type RevisionPair, samePair} from '../projections/pairs.ts'
import {pairOf, type Choice, type RepositoryFacts} from './model.ts'

/** A pair as the CLI gives it, without its empty before. */
export const revisions = (pair: {before?: string | null; after: string}): RevisionPair => ({
  ...(pair.before ? {before: pair.before} : {}),
  after: pair.after,
})

/** The choice as the CLI listed it, when it lists it (the standard choices and bookmarks). */
export function listing(choice: Choice, facts: RepositoryFacts): ViewChoiceListing | undefined {
  return facts.view?.choices?.find(item => item.id === choice.id)
}

/** Whether `choice` is the one the CLI described for the folder (a pull request or two revisions also by their pair). */
export function isDescribed(choice: Choice, facts: RepositoryFacts): boolean {
  const view = facts.view
  if (view?.choice.id !== choice.id) return false
  return choice.pair ? samePair(choice.pair, revisions(view.pair)) : true
}

/** The pair a choice shows now, or none when it doesn't apply here (Branch changes on the default branch, say). */
export function resolveChoice(choice: Choice, facts: RepositoryFacts): RevisionPair | undefined {
  const id = choice.id
  if (id === 'custom' || id.startsWith('pr:')) return choice.pair
  if (id.startsWith('pair:')) return choice.pair ?? pairOf(id)
  if (isDescribed(choice, facts) && facts.view) return revisions(facts.view.pair)
  const listed = listing(choice, facts)
  return listed?.pair ? revisions(listed.pair) : undefined
}

/** Why a choice doesn't apply here, as the CLI says, for the picker. */
export function unavailableReason(choice: Choice, facts: RepositoryFacts): string | undefined {
  if (resolveChoice(choice, facts)) return undefined
  return listing(choice, facts)?.reason ?? 'not here'
}

/**
 * What the remembered choice shows now, as the CLI resolved it (refs move: the merge base, `HEAD`), or, when it no
 * longer applies, the choice the folder opens on. `automatic` says the person hasn't picked (or their pick doesn't apply).
 */
export function effectiveChoice(
  remembered: Choice | undefined,
  facts: RepositoryFacts,
): {choice: Choice; pair: RevisionPair; automatic: boolean} {
  const view = facts.view
  if (!view) return {choice: remembered ?? {id: 'now'}, pair: {after: 'working-tree'}, automatic: !remembered}
  const pair = revisions(view.pair)
  if (remembered && !view.choice.automatic && view.choice.id === remembered.id) return {choice: remembered, pair, automatic: false}
  const id = view.choice.id
  const choice: Choice = {
    id,
    ...(id.startsWith('pair:') ? {pair} : {}),
    ...(view.choice.pairTitle ? {title: view.choice.pairTitle} : {}),
  }
  return {choice, pair, automatic: true}
}

/** The choice a pair is, when the CLI resolves one to it, else two revisions (`custom`). */
export function identifyPair(pair: RevisionPair, facts: RepositoryFacts): Choice {
  const listed = facts.view?.choices?.find(item => item.available && item.pair && samePair(revisions(item.pair), pair))
  if (listed) return {id: listed.id}
  return {id: 'custom', pair: {...(pair.before ? {before: pair.before} : {}), after: pair.after}}
}
