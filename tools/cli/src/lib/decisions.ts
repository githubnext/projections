// Choosing the decision records relevant to a topic or a change, and checking them and their citations for
// `tools check`.
import {resolve} from 'node:path'
import type {Decision, DecisionSource} from './decision-format.ts'
import {loadDecisions} from './decision-records.ts'
import type {Problem} from './problems.ts'
import {git, matches} from './repo.ts'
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

/**
 * Files that write a record's ID without citing one of this repository's records: the decisions projection's and the
 * tools tests' synthetic records, a snapshot corpus whose bytes its goldens fix, and built bundles and SVG drawings,
 * whose numbers are code and coordinates.
 */
export const citationExempt = [
  '.github/projections/decisions/**',
  'tools/cli/test/**',
  'packages/extractors/php-public-api/tests/fixtures/corpus/**',
  '**/dist/**',
  '**/*.svg',
]

/**
 * How a file cites a record by name: its path, `decision 0201` (or `decisions`, `decision record`; not a date such as
 * `decision 2026-12-08`), or a `decision:` field, in YAML or JSON. Any ID counts, however high.
 */
const citation = /\.decisions\/(\d{4})|\b[Dd]ecisions? (?:record )?(\d{4})(?![\d-])|\bdecision["']?: ["']?(\d{4})\b/gu

/**
 * A record's ID written on its own: `(NNNN)`, `NNNN's`, `as NNNN allows`, the second ID of `decisions NNNN and NNNN`,
 * or the ID that starts a line after a wrapped `(decision`. Never one inside a word, a path, a file name, a version, a
 * date or a hex value: `0x`, `v0.`, `2026-`, `#`, a slash or a quote before it, or a slash, `.py` or `-` after it.
 * Nor one inside a quoted string, a code span or braces ({@link outsideQuotes}).
 */
const bareId = /(?<![\w.#:/\\'"\x60{-])(0\d{3})(?![\w:"\x60}/\\-]|'(?!s\b)|\.\w)/gu

/**
 * Spans a bare ID inside isn't a citation: a code span, a double-quoted string and a single-quoted one (its quote not
 * part of a word, so an apostrophe never opens one), each closed on the same line, escaped quotes inside included.
 *
 * Known limits, left because none occurs here and a miss fails the gate rather than hiding a citation: an escaped
 * backtick inside a template string, a code span opened with two or more backticks, and a prefixed Python string
 * (`f'…'`, `r'…'`) can leave a quoted ID exposed. If one does, write it so the ID sits against its quote.
 */
const quoted = /\x60[^\x60]*\x60|"(?:[^"\\]|\\.)*"|\B'(?:[^'\\]|\\.)*'\B/gu

/** An innermost pair of braces: blanking these until none is left blanks every pair, nested ones included. */
const innermostBraces = /\{[^{}]*\}/gu

const blank = (span: string) => ' '.repeat(span.length)

/**
 * A line with its code spans, quoted strings and brace pairs closed on it blanked out, so the columns of what's left
 * don't move. Strings go first, so a brace inside one can't pair with one outside.
 */
export function outsideQuotes(text: string): string {
  let rest = text.replaceAll(quoted, blank)
  for (let next = rest.replaceAll(innermostBraces, blank); next !== rest; next = rest.replaceAll(innermostBraces, blank)) {
    rest = next
  }
  return rest
}

/** The lines git finds for an extended regular expression in the tracked text files, less the exempt ones. */
function grep(root: string, pattern: string): {file: string; line: number; text: string}[] {
  const exempt = citationExempt.map(glob => `:(exclude,glob)${glob}`)
  return (git(root, ['grep', '-nIE', '-e', pattern, '--', '.', ...exempt]) ?? '')
    .split('\n')
    .filter(Boolean)
    .map(found => {
      const [, file = '', line = '', text = ''] = /^(.*?):(\d+):(.*)$/su.exec(found) ?? []
      return {file, line: Number(line), text}
    })
}

/**
 * Each citation in the repository's tracked files of a record `ids` doesn't hold, such as one retired before 0200: by
 * name, any ID; on its own, an ID no higher than the last record's, so a file mode such as `0644` isn't one.
 */
export function citationProblems(root: string, ids: ReadonlySet<string>): Problem[] {
  const last = [...ids].toSorted().at(-1) ?? ''
  const named = grep(root, String.raw`\.decisions/[0-9]{4}|[Dd]ecisions? (record )?[0-9]{4}|decision["']?: ["']?[0-9]{4}`).flatMap(found =>
    [...found.text.matchAll(citation)].map(match => ({...found, id: match[1] ?? match[2] ?? match[3] ?? ''})),
  )
  const bare = grep(root, String.raw`(^|[^0-9A-Za-z.#:/_-])0[0-9]{3}([^0-9A-Za-z_:-]|$)`).flatMap(found =>
    [...found.text.matchAll(bareId)]
      .filter(match => outsideQuotes(found.text).startsWith(match[0], match.index))
      .map(match => ({...found, id: match[1] ?? ''}))
      .filter(cited => /[1-9]/u.test(cited.id) && cited.id <= last),
  )
  const seen = new Set<string>()
  return [...named, ...bare]
    .filter(cited => !ids.has(cited.id))
    .filter(cited => {
      const key = `${cited.file}:${cited.line}:${cited.id}`
      if (seen.has(key)) return false
      seen.add(key)
      return true
    })
    .toSorted((a, b) => a.file.localeCompare(b.file) || a.line - b.line)
    .map(cited => ({
      file: cited.file,
      line: cited.line,
      message: `cites decision ${cited.id}, which no record in .decisions/ holds: cite the record that holds it now (the records before 0200 were retired; see .decisions/README.md)`,
    }))
}

/** Every problem with the records, then every citation of a record that doesn't exist. For `tools check`. */
export function decisionProblems(root: string, env: NodeJS.ProcessEnv = process.env): {problems: Problem[]; warnings: Problem[]} {
  const loaded = loadDecisions(root, {env})
  const own = new Set(loaded.decisions.filter(decision => decision.source.root === resolve(root)).map(decision => decision.id))
  return {problems: [...loaded.problems, ...(loaded.problems.length ? [] : citationProblems(root, own))], warnings: loaded.warnings}
}
