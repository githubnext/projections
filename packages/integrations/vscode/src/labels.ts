/*
 * The two sides of a Before → After pair, as the CLI names them for every surface (`GET /api/view`), and how long ago
 * something happened, for a result's observation. Nothing here imports VS Code, so it is unit tested on its own.
 */
import type {ViewSide} from '@githubnext/projections-schemas/runner'
import {countWords, plural} from './plural.ts'
import {
  daysBelow,
  daysPerMonth,
  daysPerWeek,
  daysPerYear,
  hoursPerDay,
  minutesPerHour,
  msPerSecond,
  secondsPerMinute,
  weeksBelowDays,
} from './constants.ts'

/** The repository's names for commits, from `GET /api/pairs`. */
export interface RefNames {
  head?: {branch?: string; commit?: string}
  branches?: {name: string; commit?: string; current?: boolean}[]
  tags?: {name: string; commit?: string}[]
  mergeBase?: string
  defaultBranch?: string
}

/** One side of a pair as the CLI names it (`GET /api/view`): `main`, `Working tree`, `merge base with main`, a short commit. */
export type SideLabel = ViewSide

/** "just now", "5 minutes ago", "yesterday", "2 days ago", "3 weeks ago", "4 months ago", "2 years ago". */
export function relativeAge(date: string | undefined, now: number = Date.now()): string | undefined {
  const time = date ? Date.parse(date) : NaN
  if (!Number.isFinite(time)) return undefined
  const seconds = Math.max(0, Math.round((now - time) / msPerSecond))
  if (seconds < secondsPerMinute) return 'just now'
  const minutes = Math.round(seconds / secondsPerMinute)
  if (minutes < minutesPerHour) return `${plural(minutes, countWords.minute)} ago`
  const hours = Math.round(minutes / minutesPerHour)
  if (hours < hoursPerDay) return `${plural(hours, countWords.hour)} ago`
  const days = Math.round(hours / hoursPerDay)
  if (days === 1) return 'yesterday'
  if (days < daysBelow) return `${days} days ago`
  if (days < weeksBelowDays) return `${Math.round(days / daysPerWeek)} weeks ago`
  if (days < daysPerYear) return `${Math.round(days / daysPerMonth)} months ago`
  return `${plural(Math.round(days / daysPerYear), countWords.year)} ago`
}
