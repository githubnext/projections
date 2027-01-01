// Choosing the decision records relevant to a topic or a change, and checking them for `tools check`.
import type {Decision, DecisionSource} from './decision-format.ts'
import {loadDecisions} from './decision-records.ts'
import type {Problem} from './problems.ts'
import {matches} from './repo.ts'
import {decisionBodyScore, decisionKeywordScore, decisionPhraseScore, decisionPrefixLength, decisionTitleScore} from '../constants.ts'

export interface Reason {
  decision: Decision
  /** Why it was chosen: the words it matched, a changed file it governs, or that it always applies. */
  why: string[]
  score: number
}

/** Lowercase words of a query, without duplicates. */
export function queryWords(words: readonly string[]): string[] {
  return [
    ...new Set(
      words
        .join(' ')
        .toLowerCase()
        .split(/[^\p{L}\p{N}]+/u)
        .filter(Boolean),
    ),
  ]
}

/** Whether `text` holds `word`: inside longer words for words of a few letters or more, else as a whole word. */
function holds(text: string, word: string): boolean {
  // A plural finds its singular too: `toolchains` finds `toolchain`.
  const singular = /[^s]s$/u.test(word) ? word.slice(0, -1) : word
  if (singular.length >= decisionPrefixLength) return text.includes(singular)
  return new RegExp(`(?:^|[^\\p{L}\\p{N}])${word}(?:$|[^\\p{L}\\p{N}])`, 'u').test(text)
}

/** Ranks decisions by the query's words: those matching more of the words first, then by where they matched. */
export function searchDecisions(decisions: readonly Decision[], words: readonly string[]): Reason[] {
  const query = queryWords(words)
  if (!query.length) return []
  const phrase = words.join(' ').trim().toLowerCase()
  return decisions
    .map(decision => {
      const title = `${decision.id} ${decision.title}`.toLowerCase()
      const keywords = decision.keywords.join(' · ').toLowerCase()
      const body = decision.body.toLowerCase()
      const matched = query.filter(word => holds(title, word) || holds(keywords, word) || holds(body, word))
      const weight = (word: string) =>
        (holds(title, word) ? decisionTitleScore : 0) +
        (holds(keywords, word) ? decisionKeywordScore : 0) +
        (holds(body, word) ? decisionBodyScore : 0)
      const together = query.length > 1 && (title.includes(phrase) || keywords.includes(phrase)) ? decisionPhraseScore : 0
      const score = matched.reduce((total, word) => total + weight(word), together)
      return {decision, why: [`matches ${matched.join(', ')}`], score, matched: matched.length}
    })
    .filter(found => found.matched > 0)
    .toSorted((a, b) => b.matched - a.matched || b.score - a.score || a.decision.id.localeCompare(b.decision.id))
    .map(({matched: _matched, ...reason}) => reason)
}

/** Decisions whose `paths` govern any of `files` (paths relative to each decision's repository). */
export function governing(decisions: readonly Decision[], files: (source: DecisionSource) => readonly string[]): Reason[] {
  return decisions.flatMap(decision => {
    if (!decision.paths.length) return []
    const governed = files(decision.source).filter(path => matches(path, decision.paths))
    if (!governed.length) return []
    const [first] = governed
    const more = governed.length > 1 ? ` and ${governed.length - 1} more` : ''
    return [{decision, why: [`governs ${first ?? ''}${more}`], score: governed.length}]
  })
}

/** Every decision, without a reason of its own: each is short, and each applies to every change it bears on. */
export function every(decisions: readonly Decision[]): Reason[] {
  return decisions.map(decision => ({decision, why: [], score: 0}))
}

/** Joins selections, keeping the first-listed order and every reason. */
export function merge(...selections: readonly Reason[][]): Reason[] {
  const merged = new Map<Decision, Reason>()
  for (const reason of selections.flat()) {
    const known = merged.get(reason.decision)
    if (known) merged.set(reason.decision, {...known, why: [...known.why, ...reason.why]})
    else merged.set(reason.decision, reason)
  }
  return [...merged.values()]
}

/** Whether a status is shown: accepted (and proposed) by default; superseded ones only when asked for. */
export function visible(decision: Decision, includeSuperseded: boolean): boolean {
  return includeSuperseded || decision.status !== 'superseded'
}

/** Every problem with the records. For `tools check`. */
export function decisionProblems(root: string, env: NodeJS.ProcessEnv = process.env): {problems: Problem[]; warnings: Problem[]} {
  const loaded = loadDecisions(root, {env})
  return {problems: loaded.problems, warnings: loaded.warnings}
}
