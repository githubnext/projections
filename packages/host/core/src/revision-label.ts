// How hosts name a revision in one line: `main · "Add auth" · 2 days ago`. Pair pickers, pane labels and chips read
// these parts back, so the format and its parsing live here, once.

import {msPerSecond, secondsPerDay, secondsPerHour, secondsPerMinute, secondsPerMonth, secondsPerYear} from './constants.js'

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
 * A revision label's parts (`formatRevisionLabel` reversed). Any text works: without separators it is all `name`; the
 * last part is `when` only if it reads as an age.
 */
export function parseRevisionLabel(label: string): RevisionLabelParts & {subject?: string | undefined} {
  const parts = label.split(separator)
  const name = (parts.shift()?.trim() ?? '') || label
  const when = parts.length && agePattern.test(parts.at(-1)!) ? parts.pop() : undefined
  const detail = parts.length ? parts.join(separator) : undefined
  const subject = detail && /^".*"$/u.test(detail) ? detail.slice(1, -1) : undefined
  return {name, ...(detail ? {detail} : {}), ...(subject ? {subject} : {}), ...(when ? {when} : {})}
}

/** A revision label's name alone (`main`), for compact pickers and chips. */
export const revisionLabelName = (label: string): string => parseRevisionLabel(label).name

/** How long ago an ISO date was, coarsely: `just now`, `5 minutes ago`, `2 days ago`; undefined for no date. */
export function revisionAge(date: string | undefined, now = Date.now()): string | undefined {
  const time = date ? Date.parse(date) : NaN
  if (!Number.isFinite(time)) return undefined
  const seconds = Math.max(0, Math.round((now - time) / msPerSecond))
  const units: [string, string, number][] = [
    ['year', 'years', secondsPerYear],
    ['month', 'months', secondsPerMonth],
    ['day', 'days', secondsPerDay],
    ['hour', 'hours', secondsPerHour],
    ['minute', 'minutes', secondsPerMinute],
  ]
  for (const [one, other, size] of units) {
    const count = Math.floor(seconds / size)
    if (count >= 1) return `${count} ${count === 1 ? one : other} ago`
  }
  return 'just now'
}
