// Slices of a label's runs by character, for laying out what a card draws of a label (a route's path after its pill).
import type {LabelRun} from './label-runs.js'

/** The text runs join to. */
export const runsText = (runs: readonly LabelRun[]): string => runs.map(run => run.text).join('')

/** A label's runs from its character `from` on (its runs join to it). */
export function runsAfter(runs: readonly LabelRun[], from: number): LabelRun[] {
  let skip = from
  const kept: LabelRun[] = []
  for (const run of runs) {
    if (skip >= run.text.length) {
      skip -= run.text.length
      continue
    }
    kept.push({text: run.text.slice(skip), format: run.format})
    skip = 0
  }
  return kept
}
