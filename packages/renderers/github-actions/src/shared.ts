// What a matrix's grid runs share, and the runs listed beside the grid (an `include`'s) that have a value otherwise.
import {gridRuns} from './axes.js'
import type {Run, Side} from './model.js'
import {valueText} from './runs.js'

/** What each revision's grid runs share (`sharedBy`), which a run off the grid is read against. */
export interface Shared {
  old: readonly {key: string; text: string}[]
  now: readonly {key: string; text: string}[]
}

/** The values a run has unlike those every grid run shares, each with its key: `experimental true`. */
export const unlike = (run: Run, shared: Shared['now']) =>
  shared.flatMap(({key, text}) =>
    key in run.values && valueText(run.values[key]) !== text ? [`${key} ${valueText(run.values[key])}`] : [],
  )

/**
 * The runs whose shared values are the job's "Every run": the grid's, when there is a grid, so a dimension with one
 * value (`experimental: [false]`) reads as what they share even when an `include` run sets it otherwise (which says so
 * on its own); else every run.
 */
export const sharedBy = (runs: readonly Run[], gridded: boolean) => (gridded ? gridRuns(runs) : runs)

/**
 * Whether what the grid's runs share isn't every run's: a run listed beside the grid (an `include`) has a value of its
 * own for one of them, in the revisions the side draws. The shared values are then titled as the grid's.
 */
export function sharedOnlyByGrid(side: Side, listed: {old: readonly Run[]; now: readonly Run[]}, shared: Shared): boolean {
  const differs = (runs: readonly Run[], values: Shared['now']) => runs.some(run => unlike(run, values).length > 0)
  const old = side !== 'after' && differs(listed.old, shared.old)
  const now = side !== 'before' && differs(listed.now, shared.now)
  return old || now
}
