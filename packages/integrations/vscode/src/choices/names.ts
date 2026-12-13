import type {ViewChoiceListing, ViewDescription} from '@githubnext/projections-schemas/runner'
import type {Choice, RepositoryFacts} from './model.ts'
import {isDescribed, listing} from './resolve.ts'

/**
 * What a choice is called, as the CLI names it (`GET /api/view`): the folder's own choice from its description, the
 * others from its listing, and a pinned tab's from the description it asked for (`described`). Nothing here names a
 * choice itself: a choice the CLI hasn't named yet reads as its title, or two revisions, until it has.
 */
type Named = Pick<ViewChoiceListing, 'name' | 'detail' | 'icon' | 'meaning' | 'fact'>

/** What the CLI says of a choice: the description given (a pinned tab's), the folder's, or its listing. */
function named(choice: Choice, facts: RepositoryFacts, described?: ViewDescription): Named | undefined {
  if (described?.choice.id === choice.id) return described.choice
  if (isDescribed(choice, facts)) return facts.view?.choice
  return listing(choice, facts)
}

/** A choice's name: `Current state`, `Branch changes`, `PR #12`, `Since v1.0`, a recent commit's subject, `Two revisions`. */
export function choiceName(choice: Choice, facts: RepositoryFacts, described?: ViewDescription): string {
  return named(choice, facts, described)?.name ?? choice.title ?? 'Two revisions'
}

/** What `HEAD` adds on a branch, or the files uncommitted: `3 commits + 1 uncommitted`, `2 files uncommitted`. */
export function choiceSize(facts: RepositoryFacts): string | undefined {
  return facts.view?.choice.size ?? undefined
}

/** What a choice adds to its name: `main → your files · 3 commits + 1 uncommitted`, as the CLI words it. */
export function choiceDetail(choice: Choice, facts: RepositoryFacts, described?: ViewDescription): string {
  return named(choice, facts, described)?.detail ?? ''
}

/** `Branch changes · main → your files · 3 commits + 1 uncommitted`. */
export function choiceText(choice: Choice, facts: RepositoryFacts, described?: ViewDescription): string {
  const detail = choiceDetail(choice, facts, described)
  return detail ? `${choiceName(choice, facts, described)} · ${detail}` : choiceName(choice, facts, described)
}

/** The codicon for a choice. */
export function choiceIcon(choice: Choice, facts: RepositoryFacts, described?: ViewDescription): string {
  return named(choice, facts, described)?.icon ?? 'git-compare'
}

/** What a choice is for, in a sentence. */
export function choiceMeaning(choice: Choice, facts: RepositoryFacts): string {
  return named(choice, facts)?.meaning ?? 'Two revisions you chose: a Before compared with an After.'
}

/**
 * A choice row's short fact, which fits a narrow side bar: `1 file`, `3 commits`, a short commit, `a1b2c3d → e4f5a6b`,
 * or `unavailable`.
 */
export function choiceFact(choice: Choice, facts: RepositoryFacts): string {
  return named(choice, facts)?.fact ?? ''
}
