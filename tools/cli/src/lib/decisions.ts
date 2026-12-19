// Choosing the decision records relevant to a topic or a change, and the list of invariants generated from them into
// .decisions/README.md, which CONTRIBUTING.md and AGENTS.md point at.
import {dirname, join, relative, resolve} from 'node:path'
import {decisionsDirectory, type Decision, type DecisionSource} from './decision-format.ts'
import {loadDecisions} from './decision-records.ts'
import type {Problem} from './problems.ts'
import {matches, posix, readText} from './repo.ts'
import {decisionBodyScore, decisionKeywordScore, decisionPhraseScore, decisionPrefixLength, decisionTitleScore} from '../constants.ts'

/** The generated region that lists the invariants, in the records' own README. */
export const invariantsRegion = {file: `${decisionsDirectory}/README.md`, name: 'invariants'}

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

/** Invariants and principles: they apply to every change. */
export function standing(decisions: readonly Decision[]): Reason[] {
  return decisions
    .filter(decision => decision.kind !== 'decision')
    .map(decision => ({decision, why: [`a standing ${decision.kind}`], score: 0}))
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

// The invariants list in .decisions/README.md

const regionStart = `<!-- generated: ${invariantsRegion.name} -->`
const regionEnd = `<!-- end generated: ${invariantsRegion.name} -->`

/** Markdown written in `file`, with its relative links made relative to `to`'s directory instead. */
export function relink(markdown: string, file: string, to: string): string {
  const link = (target: string) => posix(relative(dirname(to), join(dirname(file), target)))
  return markdown.replaceAll(/\]\(([^)\s]+)\)/gu, (whole, target: string) =>
    /^[a-z][a-z0-9+.-]*:|^#|^\//iu.test(target) ? whole : `](${link(target)})`,
  )
}

/** The invariants as a Markdown list: each accepted one's decision as written, then a link to its record. */
export function invariantsList(decisions: readonly Decision[]): string {
  const to = invariantsRegion.file
  const items = decisions
    .filter(decision => decision.kind === 'invariant' && decision.status === 'accepted')
    .toSorted((a, b) => a.id.localeCompare(b.id))
    .map(
      decision => `- ${relink(decision.statement, decision.file, to)} ([${decision.id}](${posix(relative(dirname(to), decision.file))}))`,
    )
  return items.join('\n')
}

/** The text between a region's markers, or undefined when the file has none. */
export function regionText(text: string): string | undefined {
  const start = text.indexOf(regionStart)
  const end = text.indexOf(regionEnd)
  if (start < 0 || end < start) return undefined
  return text.slice(start + regionStart.length, end).trim()
}

/** `text` with the region's content replaced. */
export function withRegion(text: string, content: string): string | undefined {
  const start = text.indexOf(regionStart)
  const end = text.indexOf(regionEnd)
  if (start < 0 || end < start) return undefined
  return `${text.slice(0, start + regionStart.length)}\n\n${content}\n\n${text.slice(end)}`
}

const collapse = (text: string) => text.replaceAll(/\s+/gu, ' ').trim()

/** Whether the README lists the invariants the records hold. Line wrapping is the formatter's, so it is ignored. */
export function regionProblems(root: string, decisions: readonly Decision[]): Problem[] {
  const text = readText(root, invariantsRegion.file)
  if (text === undefined) return []
  const current = regionText(text)
  if (current === undefined) {
    return [{file: invariantsRegion.file, line: undefined, message: `has no "${regionStart}" … "${regionEnd}" region for the invariants`}]
  }
  if (collapse(current) === collapse(invariantsList(decisions))) return []
  const line = text.slice(0, text.indexOf(regionStart)).split('\n').length
  return [
    {
      file: invariantsRegion.file,
      line,
      message:
        'the invariants list differs from the kind: invariant records in .decisions/; regenerate it (node tools/scripts/decisions.mjs)',
    },
  ]
}

/** Every problem with the records, then with the list generated from them. For `tools check`. */
export function decisionProblems(root: string, env: NodeJS.ProcessEnv = process.env): {problems: Problem[]; warnings: Problem[]} {
  const loaded = loadDecisions(root, {env})
  const own = loaded.decisions.filter(decision => decision.source.root === resolve(root))
  return {problems: [...loaded.problems, ...(loaded.problems.length ? [] : regionProblems(root, own))], warnings: loaded.warnings}
}
