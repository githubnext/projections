// How hosts name a revision in one line: `main · "Add auth" · 2 days ago`. A revision's parts travel as data
// (`RevisionFacts`), worded in the viewer's language where they are shown (`revisionLabelText`); labels that came
// without them are still read back here, once (`parseRevisionLabel`), for hosts that only send the text.

import {
  msPerSecond,
  secondsPerDay,
  secondsPerHour,
  secondsPerMinute,
  secondsPerMonth,
  secondsPerYear,
  shortCommitLength,
} from './constants.js'
import {formatHostMessage, hostMessages, type HostMessages, type RevisionAgeUnit} from './messages.js'

/**
 * A revision's parts as data, which a host words in the viewer's language (`revisionLabelText`) and a pane chip or
 * picker draws without reading a label back: set on an `ExtractionChoice` as its `revision`, and given to the views as
 * `beforeRevision` and `afterRevision`.
 */
export interface RevisionFacts {
  /** What it is: `working-tree`, `branch`, `tag`, `merge-base` or `commit` (as the CLI's description's sides say). */
  kind: 'working-tree' | 'branch' | 'tag' | 'merge-base' | 'commit'
  /** Its name as written, an identifier: `main`, `v1.0`, `HEAD~1`, or the short commit when nothing names it. */
  name: string
  /** Its commit, full or short. */
  commit?: string | undefined
  /** The commit's subject, as written. */
  subject?: string | undefined
  /** When it was committed, an ISO 8601 date. */
  date?: string | undefined
  /** For the working tree: whether it has uncommitted changes. */
  uncommitted?: boolean | undefined
}

/** A revision label's parts: its name (an identifier: a branch, tag, commit or `HEAD~1`), its detail, and its age. */
export interface RevisionLabelParts {
  name: string
  /** The commit's subject in quotes (`"Add auth"`), or the short commit beside a named ref. */
  detail?: string | undefined
  /** How long ago it was (`revisionAge`): `2 days ago`, `just now`. */
  when?: string | undefined
}

const separator = ' · '
const agePattern = /\bago$|^just now$/u

/** A revision label from its parts: `main · "Add auth" · 2 days ago`, leaving out the parts it lacks. */
export const formatRevisionLabel = ({name, detail, when}: RevisionLabelParts): string =>
  [name, detail, when].filter(Boolean).join(separator)

/**
 * A revision label's parts (`formatRevisionLabel` reversed), for a label that came without its facts. Any text works:
 * without separators it is all `name`; the last part is `when` only if it reads as an English age.
 */
export function readRevisionLabel(label: string): RevisionLabelParts & {subject?: string | undefined} {
  const parts = label.split(separator)
  const name = (parts.shift()?.trim() ?? '') || label
  const when = parts.length && agePattern.test(parts.at(-1)!) ? parts.pop() : undefined
  const detail = parts.length ? parts.join(separator) : undefined
  const subject = detail && /^".*"$/u.test(detail) ? detail.slice(1, -1) : undefined
  return {name, ...(detail ? {detail} : {}), ...(subject ? {subject} : {}), ...(when ? {when} : {})}
}

/**
 * A revision label's parts (`formatRevisionLabel` reversed). Any text works: without separators it is all `name`; the
 * last part is `when` only if it reads as an English age.
 *
 * @deprecated Give a choice its parts as data instead (`ExtractionChoice.revision`, a `RevisionFacts`) and the views
 * `beforeRevision` and `afterRevision`: pane chips and the pair picker read the facts, and `revisionLabelText` words
 * them in the viewer's language. Kept for labels that come without facts (deprecations: host-revision-label-parsing).
 */
export function parseRevisionLabel(label: string): RevisionLabelParts & {subject?: string | undefined} {
  return readRevisionLabel(label)
}

/**
 * A revision label's name alone (`main`), for compact pickers and chips.
 *
 * @deprecated Read the name from the choice's facts (`ExtractionChoice.revision`, `revisionName`) instead: the pair
 * picker and pane chips do. Kept for labels that come without facts (deprecations: host-revision-label-parsing).
 */
export const revisionLabelName = (label: string): string => readRevisionLabel(label).name

/** The units a revision's age is counted in, largest first, with the seconds in each. */
const ageUnits: readonly (readonly [RevisionAgeUnit, number])[] = [
  ['year', secondsPerYear],
  ['month', secondsPerMonth],
  ['day', secondsPerDay],
  ['hour', secondsPerHour],
  ['minute', secondsPerMinute],
]

/**
 * How long ago an ISO date was, coarsely, in `messages` (`revision.age`, `revision.just-now`; English by default):
 * `just now`, `5 minutes ago`, `2 days ago`; undefined for no date.
 */
export function revisionAge(date: string | undefined, now = Date.now(), messages: HostMessages = hostMessages): string | undefined {
  const time = date ? Date.parse(date) : NaN
  if (!Number.isFinite(time)) return undefined
  const seconds = Math.max(0, Math.round((now - time) / msPerSecond))
  for (const [unit, size] of ageUnits) {
    const count = Math.floor(seconds / size)
    if (count >= 1) return formatHostMessage('revision.age', {count, unit}, messages, {isolate: false})
  }
  return messages['revision.just-now']
}

/**
 * A side's label, as views say it in accessible names and tooltips: the host's own (`label`), else its revision's
 * (`revisionLabelText`, in `messages`), so a side whose chip draws its revision is named by it too, else `side`, the
 * side in words (`Before`). A `null` label is no label, as `undefined` is.
 */
export function sideLabel<Label>(
  label: Label | null | undefined,
  revision: RevisionFacts | undefined,
  side: string,
  messages: HostMessages = hostMessages,
): Label | string {
  if (label !== undefined && label !== null) return label
  else if (revision) return revisionLabelText(revision, messages)
  else return side
}

/** A revision's name in `messages`: the working tree's (`revision.working-tree`), else its name as written. */
export function revisionName(facts: RevisionFacts, messages: HostMessages = hostMessages): string {
  if (facts.kind === 'working-tree') return messages['revision.working-tree']
  else return facts.name
}

/** A commit's hash abbreviated as `git rev-parse --short` gives it: 7 to 39 hexadecimal digits. */
const abbreviatedHash = /^[0-9a-f]{7,39}$/iu

/**
 * Whether `name` names `commit` by its hash, in full or abbreviated (`57b6e79`), rather than by a ref. Shorter hex
 * names are refs: a branch may well be called `cafe`.
 */
function namesCommit(name: string, commit: string): boolean {
  const lower = name.toLowerCase()
  return lower === commit.toLowerCase() || (abbreviatedHash.test(name) && commit.toLowerCase().startsWith(lower))
}

/**
 * The short commit a revision label shows beside a named ref (`HEAD~30 · 57b6e797`); none for a commit named by its
 * hash. A branch or tag is a name whatever it looks like (a branch may be called `57b6e79`), so it keeps its commit.
 */
function besideCommit(facts: RevisionFacts): string | undefined {
  if (facts.kind === 'working-tree' || !facts.commit) return undefined
  else if (facts.kind === 'commit' && namesCommit(facts.name, facts.commit)) return undefined
  else return facts.commit.slice(0, shortCommitLength)
}

/**
 * What a pane chip draws of a revision after its name: the commit's subject as written, else that the working tree has
 * uncommitted changes, else the short commit beside a named ref (an identifier, `commit: true`).
 */
export function revisionChipDetail(
  facts: RevisionFacts,
  messages: HostMessages = hostMessages,
): {text: string; commit: boolean} | undefined {
  const commit = besideCommit(facts)
  if (facts.subject) return {text: facts.subject, commit: false}
  else if (facts.kind === 'working-tree' && facts.uncommitted) return {text: messages['revision.uncommitted'], commit: false}
  else if (commit) return {text: commit, commit: true}
  else return undefined
}

/**
 * A revision's whole label in `messages` (English by default), from its facts: its name (or the working tree's, then
 * that it has uncommitted changes), the commit's subject in quotes or, without one, the short commit beside a named
 * ref, and how long ago it was committed, joined by `revision.separator`: `main · "Add auth" · 2 days ago`,
 * `Working tree · uncommitted changes`, `HEAD~30 · 57b6e797 · 1 hour ago`.
 */
export function revisionLabelText(facts: RevisionFacts, messages: HostMessages = hostMessages, now = Date.now()): string {
  const uncommitted = facts.kind === 'working-tree' && facts.uncommitted ? messages['revision.uncommitted'] : undefined
  const detail = facts.subject
    ? formatHostMessage('revision.subject', {subject: facts.subject}, messages, {isolate: false})
    : besideCommit(facts)
  const parts = [revisionName(facts, messages), uncommitted, detail, revisionAge(facts.date, now, messages)]
  return parts.filter(part => part !== undefined && part !== '').join(messages['revision.separator'])
}
