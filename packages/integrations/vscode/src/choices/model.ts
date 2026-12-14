/*
 * What projection tabs look at, as one choice rather than two revisions: Current state (your files alone), Uncommitted
 * changes, Branch changes, a pull request, Last commit, a release, a bookmark, a recent commit, or two revisions. A choice
 * resolves to a Before → After pair from what the CLI says (`GET /api/view`, which resolves and names every choice for
 * every surface; `resolve.ts` and `names.ts` only look its answer up), and keeps its identity
 * (`now`, `uncommitted`, `branch`, … stay internal) so the Viewing control and the status bar name the choice rather
 * than its refs. Nothing here imports VS Code, so it is unit tested on its own: its modules import each other with `.ts`
 * specifiers, which Node loads from source.
 */

import type {ViewDescription} from '@githubnext/projections-schemas/runner'
import {type RevisionPair, type SuggestedPair, samePair} from '../projections/pairs.ts'

/**
 * A choice: its identity (`now`, `uncommitted`, `branch`, `pr:<n>`, `last-commit`, `release`, `bookmark:<id>`,
 * `pair:<before>..<after>` (a recent commit chosen in the Viewing view) or `custom` (Compare two revisions…)) and, for a
 * pull request, a recent commit or two revisions, the pair it resolved to and its title, which the repository can't
 * resolve again.
 */
export interface Choice {
  id: string
  pair?: RevisionPair
  /** A pull request's `#12 Fix the login`, or a found pair's commit subject. */
  title?: string
}

/** What the repository says, for resolving choices and naming them. */
export interface RepositoryFacts {
  /** `HEAD`'s commit; none in a repository without commits. */
  head?: string
  branch?: string
  defaultBranch?: string
  /** The merge base of `HEAD` with the default branch, when `HEAD` is on another branch. */
  mergeBase?: string
  /** Whether the working tree has uncommitted changes. */
  dirty: boolean
  /** `GET /api/pairs`' suggestions (by `source`: `merge-base`, `working-tree`, `parent`, `tag`, `bookmark`). */
  suggestions: SuggestedPair[]
  bookmarks: (SuggestedPair & {id?: string})[]
  /**
   * The CLI's description of what the folder's tabs show (`GET /api/view`, opening on the person's own work), with every
   * choice it offers and whether each applies here: what every choice is called and resolves to.
   */
  view?: ViewDescription | undefined
}

/** A pair choice's identity, `pair:<before>..<after>`, for a recent commit chosen in the Viewing view. */
export function pairChoiceId(pair: RevisionPair): string {
  return `pair:${pair.before ?? ''}..${pair.after}`
}

/** The pair a `pair:<before>..<after>` identity names. */
export const pairOf = (id: string): RevisionPair | undefined => {
  if (!id.startsWith('pair:') || /[\n\r\u2028\u2029]/u.test(id)) return undefined
  const names = id.slice('pair:'.length)
  // The last `..` that leaves a nonempty after.
  const tail = '..'.length + 1
  const at = names.length < tail ? -1 : names.lastIndexOf('..', names.length - tail)
  if (at < 0) return undefined
  const before = names.slice(0, at)
  return {...(before ? {before} : {}), after: names.slice(at + 2)}
}

/** Whether two choices are the same choice (a custom pair or a pull request also by its pair). */
export function sameChoice(a: Choice | undefined, b: Choice | undefined): boolean {
  if (!a || a.id !== b?.id) return false
  return a.id === 'custom' ? samePair(a.pair, b.pair) : true
}

/** Whether a choice (and the pair asked for, if any) is the one shown, whose description the folder already has. */
export function isShown(choice: Choice, pair: RevisionPair | undefined, shown: {choice: Choice; pair: RevisionPair | undefined}): boolean {
  return sameChoice(choice, shown.choice) && (!pair || samePair(pair, shown.pair))
}

/**
 * Whether a pick showed nothing new: the person picked the choice already picked (not one the repository chose) and it
 * still shows the same pair. A pull request picked again after a new commit shows another pair, so open tabs follow it.
 */
export function repeatsPick(
  before: {choice: Choice | undefined; automatic: boolean; pair: RevisionPair | undefined},
  after: {choice: Choice; pair: RevisionPair | undefined},
): boolean {
  return !before.automatic && sameChoice(after.choice, before.choice) && samePair(before.pair, after.pair)
}

/** A choice's identity, if it is one this extension knows (for commands and remembered state). */
export function isChoice(value: unknown): value is Choice {
  const choice = value as Partial<Choice> | null
  if (typeof choice?.id !== 'string') return false
  const known =
    ['now', 'uncommitted', 'branch', 'last-commit', 'release', 'custom'].includes(choice.id) ||
    /^pr:\d+$/u.test(choice.id) ||
    /^bookmark:.+$/u.test(choice.id) ||
    pairOf(choice.id) !== undefined
  const pair = choice.pair as Partial<RevisionPair> | undefined
  const pairOk = pair === undefined || (typeof pair.after === 'string' && (pair.before === undefined || typeof pair.before === 'string'))
  return known && pairOk && (choice.id === 'custom' || choice.id.startsWith('pr:') ? Boolean(pair) : true)
}
