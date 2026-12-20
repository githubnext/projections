// A label's runs, or a name's, by character: what a row shows of them where it writes them otherwise.
import {normalizedRuns, type LabelRun} from '@githubnext/projections-renderer-sdk/presentation'

/** The text runs join to. */
export const runsText = (runs: readonly LabelRun[]): string => runs.map(run => run.text).join('')

/** Runs between their characters `from` and `to`, each run in its format. */
export function runsWithin(runs: readonly LabelRun[], from: number, to = Number.POSITIVE_INFINITY): LabelRun[] {
  let start = 0
  const kept: LabelRun[] = []
  for (const run of runs) {
    const end = start + run.text.length
    const text = run.text.slice(Math.max(from - start, 0), Math.max(to - start, 0))
    if (text) kept.push({...run, text})
    start = end
  }
  return kept
}

/**
 * Runs from their character `from` on, each run in its format: what a route's name shows after its method's pill
 * (`POST ` cut from `POST newPet (webhook)` leaves `newPet` in code and ` (webhook)` in words).
 */
export const runsFrom = (runs: readonly LabelRun[], from: number): LabelRun[] => runsWithin(runs, from)

/** How many characters two strings share at their ends, from their last, at most `limit`. */
function sharedEnd(a: string, b: string, limit: number): number {
  let shared = 0
  while (shared < limit && a[a.length - 1 - shared] === b[b.length - 1 - shared]) shared++
  return shared
}

/** How many characters two strings share at their starts, at most `limit`. */
function sharedStart(a: string, b: string, limit: number): number {
  let shared = 0
  while (shared < limit && a[shared] === b[shared]) shared++
  return shared
}

/**
 * The runs of `shown`, text a row writes from a name it has as `runs` with one stretch of it changed (`routeNameUnder`:
 * a route without its section's prefix, `GET /pets` of `GET /api/pets`, or with a note after it). What it keeps of the
 * name at its end, then at its start, keeps the name's runs; what it puts in place of the rest is code.
 */
export function alignedRuns(runs: readonly LabelRun[], shown: string): LabelRun[] {
  const written = runsText(runs)
  const end = sharedEnd(written, shown, Math.min(written.length, shown.length))
  const start = sharedStart(written, shown, Math.min(written.length, shown.length) - end)
  return normalizedRuns([
    ...runsWithin(runs, 0, start),
    {text: shown.slice(start, shown.length - end), format: 'code'},
    ...runsWithin(runs, written.length - end, written.length),
  ])
}
