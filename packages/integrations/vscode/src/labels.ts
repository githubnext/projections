/*
 * The two sides of a Before → After pair, as the CLI names them for every surface (`GET /api/view`), and how long ago
 * something happened, for a result's observation. Nothing here imports VS Code, so it is unit tested on its own.
 */
import type {ViewSide} from '@githubnext/projections-schemas/runner'
import {countWords, plural} from './plural.ts'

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
  const seconds = Math.max(0, Math.round((now - time) / 1000))
  if (seconds < 60) return 'just now'
  const minutes = Math.round(seconds / 60)
  if (minutes < 60) return `${plural(minutes, countWords.minute)} ago`
  const hours = Math.round(minutes / 60)
  if (hours < 24) return `${plural(hours, countWords.hour)} ago`
  const days = Math.round(hours / 24)
  if (days === 1) return 'yesterday'
  if (days < 14) return `${days} days ago`
  if (days < 60) return `${Math.round(days / 7)} weeks ago`
  if (days < 365) return `${Math.round(days / 30)} months ago`
  return `${plural(Math.round(days / 365), countWords.year)} ago`
}
