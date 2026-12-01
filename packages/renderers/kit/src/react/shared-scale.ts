// The kit's shared scale and order as hooks over a renderer's comparison model.
import {useMemo} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import {sharedOrder, sharedScale, type SharedScale} from '../shared-scale.js'

/**
 * `sharedScale` over the model's entities: one scale for both revisions, the same in the diff, either held pane and
 * at every progress. Pass a stable `value` (defined outside the component, or memoized).
 */
export function useSharedScale(model: ComparisonModel, value: (entity: Entity) => number | undefined): SharedScale {
  return useMemo(() => sharedScale(model.entities, value), [model, value])
}

/** `sharedOrder` over the model's entities: a comparator ranking entities over both revisions. Pass a stable `value`. */
export function useSharedOrder(
  model: ComparisonModel,
  value: (entity: Entity) => number | undefined,
  direction: 'ascending' | 'descending' = 'descending',
): (a: Entity, b: Entity) => number {
  return useMemo(() => sharedOrder(model.entities, value, direction), [model, value, direction])
}
