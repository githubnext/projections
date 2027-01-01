// A decision record's body: its sections (Decision, Why, then optionally Implications and Rejected alternatives), what
// is wrong with them, and its statement, the Decision section's first paragraph. decision-format.ts reads the rest.
import {clip, listItems, plain, section} from './markdown.ts'
import {decisionAlternativeShown, decisionMostSentences, decisionMostWords, decisionRecordMostWords} from '../constants.ts'

/** The sections every record's body has, in order. `Implications` and `Rejected alternatives` are optional. */
export const decisionSections = ['Decision', 'Why'] as const

/** The optional last section: each rejected alternative, then its reason, as `<alternative>: <reason>`. */
export const rejectedAlternatives = 'Rejected alternatives'

/** What's wrong with a body's rejected alternatives: the old heading, an empty section, or an entry without its reason. */
function alternativesProblems(body: string): string[] {
  if (section(body, 'Not this') !== undefined) return [`its "## Not this" section is now "## ${rejectedAlternatives}"`]
  const text = section(body, rejectedAlternatives)
  if (text === undefined) return []
  const entries = listItems(text)
  if (!entries.length) return [`its "## ${rejectedAlternatives}" section lists no alternatives`]
  return entries
    .filter(entry => !/^[^:]*\S: \S/u.test(entry))
    .map(entry => `rejected alternative "${clip(entry, decisionAlternativeShown)}" gives no reason: write "<alternative>: <reason>"`)
}

/** A section's first paragraph (or list item) on one line. */
function firstParagraphOf(markdown: string): string {
  const [first = ''] = markdown.trim().split(/\n\s*\n/u)
  return first
    .split('\n')
    .map(line => line.replace(/^[-*+] /u, '').trim())
    .join(' ')
}

/** The Decision section's first paragraph, on one line: what `tools decisions` summarizes. */
export function statementOf(body: string): string {
  return firstParagraphOf(section(body, 'Decision') ?? '')
}

/** Markdown as plain prose: no heading marks, list markers, table pipes or separator rows, and links' targets gone. */
function prose(markdown: string): string {
  return plain(
    markdown
      .split('\n')
      .filter(line => !(line.includes('|') && /^[\s|:-]+$/u.test(line)))
      .join('\n')
      .replaceAll(/^#+\s*/gmu, '')
      .replaceAll(/^\s*(?:[-*+]|\d+[.)])\s+/gmu, '')
      .replaceAll('|', ' '),
  )
}

/** Words in Markdown, read as plain prose. */
export function wordCount(markdown: string): number {
  return prose(markdown).split(/\s+/u).filter(Boolean).length
}

/**
 * Sentences in Markdown, read as plain prose: each ends at `.`, `!` or `?` (and any closing quote or bracket) before
 * the end or a word that starts with a capital letter, so `e.g. src` and `1.0 a` don't end one.
 */
export function sentenceCount(markdown: string): number {
  const text = prose(markdown).replaceAll(/\b(?:e\.g|i\.e|etc|vs)\./gu, '')
  return text.match(/[.!?]["')\]]*(?=\s+["'(\x60]?\p{Lu}|\s*$)/gu)?.length ?? 0
}

/**
 * What's wrong with a record's length: a decision is one or two sentences, and the record around it stays short
 * (.decisions/0200). There are no variances: a record that needs more is a design, which belongs in the docs.
 */
function lengthProblems(body: string): string[] {
  const decision = section(body, 'Decision') ?? ''
  const sentences = sentenceCount(decision)
  const words = wordCount(decision)
  const total = wordCount(body)
  return [
    ...(sentences > decisionMostSentences
      ? [`its "## Decision" has ${sentences} sentences: state the decision in at most ${decisionMostSentences}`]
      : []),
    ...(words > decisionMostWords ? [`its "## Decision" has ${words} words: state the decision in at most ${decisionMostWords}`] : []),
    ...(total > decisionRecordMostWords
      ? [`it has ${total} words: keep a record to ${decisionRecordMostWords}, and move design or procedure to the docs`]
      : []),
  ]
}

/** What's wrong with a body: a missing section, an empty Decision, its length, or a rejected alternative without its reason. */
export function bodyProblems(body: string): string[] {
  const missing = decisionSections.filter(heading => section(body, heading) === undefined)
  return [
    ...missing.map(heading => `has no "## ${heading}" section`),
    ...(missing.length || statementOf(body) ? [] : ['its "## Decision" section is empty']),
    ...lengthProblems(body),
    ...alternativesProblems(body),
  ]
}
