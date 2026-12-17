// Where routes cross: the kit's public crossing tests, routing's own (`crossings.ts`) counting no work.
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import * as core from './crossings.js'
import {unmetered} from './crossing-work.js'
import {sharedEndRadius} from '../constants.js'

/**
 * Where two routes cross: their sampled courses pass from one side of each
 * other to the other anywhere but within `ignore` of the given shared points
 * (a common source port, or the common target card they converge on). Routes
 * meeting at a point, or running together along a stretch, cross there once
 * if they leave on opposite sides from the ones they came from.
 */
export function routeCrossings(a: Spline, b: Spline, ignore: readonly Point[] = [], radius: number = sharedEndRadius.other): Point[] {
  return core.routeCrossings(a, b, ignore, radius, unmetered)
}

/** Where two sampled routes (see `sampleSpline`) cross, as `routeCrossings`. */
export function polylineCrossings(
  pa: readonly Point[],
  pb: readonly Point[],
  ignore: readonly Point[] = [],
  radius: number = sharedEndRadius.other,
): Point[] {
  return core.polylineCrossings(pa, pb, ignore, radius, unmetered)
}

/** Whether two sampled routes cross anywhere (see `polylineCrossings`), stopping at the first crossing. */
export function polylinesCross(
  pa: readonly Point[],
  pb: readonly Point[],
  ignore: readonly Point[] = [],
  radius: number = sharedEndRadius.other,
): boolean {
  return core.polylinesCross(pa, pb, ignore, radius, unmetered)
}

/** Whether two routes cross (see `routeCrossings`). */
export function routesCross(a: Spline, b: Spline, ignore: readonly Point[] = [], radius: number = sharedEndRadius.other): boolean {
  return core.routesCross(a, b, ignore, radius, unmetered)
}
