// What every scope of one comparison shares, from the model of every item (the host's `scope.all`): the namespaces'
// order, so switching between All and Changes never swaps two boxes, whichever keys the narrower scope leaves out; and
// the layout plan (mode and card width), so a switch never resizes a card, only moves it.
import {createStagedTimeline, scheduleSteps, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {sharedOrder} from './groups.js'
import {stagedModels} from './stages.js'
import {diffStates} from './diff-states.js'
import {buildModel} from './schema-model.js'
import {transitionPlan, type DatabaseTransitionOptions} from './transition.js'
import {diffPlan} from './diff.js'
import type {LayoutPlan} from './layout-plan.js'

/** The animated view's namespace order for `all`, as its own transition lays it out (`sharedOrder` of its stages). */
export function transitionNamespaces(all: ComparisonModel): readonly string[] | undefined {
  return sharedOrder(stagedModels(all, createStagedTimeline(all, scheduleSteps(all))).models)
}

/** The diff's namespace order for `all`, as its own diff lays it out (`sharedOrder` of both revisions' union). */
export function diffNamespaces(all: ComparisonModel): readonly string[] | undefined {
  return sharedOrder([buildModel(diffStates(all).union)])
}

/** The namespace order a view of `all` shares across its scopes, in the diff or animated; none without `all` (no scopes). */
export function scopeNamespaces(all: ComparisonModel | undefined, diff: boolean): readonly string[] | undefined {
  if (!all) return undefined
  else if (diff) return diffNamespaces(all)
  else return transitionNamespaces(all)
}

/** The layout plan a view of `all` shares across its scopes, in the diff or animated; none without `all` (no scopes). */
export function scopePlan(
  all: ComparisonModel | undefined,
  diff: boolean,
  options: Omit<DatabaseTransitionOptions, 'plan'>,
): LayoutPlan | undefined {
  if (!all) return undefined
  else if (diff) return diffPlan(all, options)
  else return transitionPlan(all, options)
}
