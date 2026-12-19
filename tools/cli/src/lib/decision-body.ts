// A decision record's body: its sections (Decision, Why, Implications, then optionally Rejected alternatives), what is
// wrong with them, and its statement, the Decision section's first paragraph. decision-format.ts reads the rest.
import {clip, listItems, section} from './markdown.ts'
import {decisionAlternativeShown} from '../constants.ts'

/** The sections a record's body has, in order. `Rejected alternatives` is optional. */
export const decisionSections = ['Decision', 'Why', 'Implications'] as const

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

/** The Decision section's first paragraph, on one line: what `tools decisions` summarizes and the invariants list shows. */
export function statementOf(body: string): string {
  return firstParagraphOf(section(body, 'Decision') ?? '')
}

/** What's wrong with a body: a missing section, an empty Decision, or a rejected alternative without its reason. */
export function bodyProblems(body: string): string[] {
  const missing = decisionSections.filter(heading => section(body, heading) === undefined)
  return [
    ...missing.map(heading => `has no "## ${heading}" section`),
    ...(missing.length || statementOf(body) ? [] : ['its "## Decision" section is empty']),
    ...alternativesProblems(body),
  ]
}
