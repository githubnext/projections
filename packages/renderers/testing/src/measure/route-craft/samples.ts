// A route sampled along its length, in screen pixels.
import {coarsestSample, finestSample, sampleCount, straightAngle, straightPrecision, straightStep, straightTolerance} from './constants.js'

/** A point on a route, in screen pixels, and how far along the route it is, in drawing units. */
export interface Sample {
  x: number
  y: number
  /** How far along the route, in its drawing units. */
  along: number
}

/** A route's length in drawing units, the screen pixels per drawing unit, and the step between its samples. */
export interface Measured {
  total: number
  scale: number
  step: number
}

/** A route's samples, with its measure (`Measured`). */
export interface Sampled extends Measured {
  points: Sample[]
}

/** A path's length, scale and sample step, without sampling it; undefined when it isn't drawn on screen. */
export function measureOf(path: SVGGeometryElement): Measured | undefined {
  const matrix = path.getScreenCTM()
  if (!matrix) return undefined
  const total = path.getTotalLength()
  const scale = Math.hypot(matrix.a, matrix.b) || 1
  return {total, scale, step: Math.max(finestSample, Math.min(coarsestSample, total / sampleCount))}
}

/** Points along a path every `finestSample` to `coarsestSample` drawing units, in screen pixels. */
export function samplesOf(path: SVGGeometryElement, measured = measureOf(path)): Sampled | undefined {
  const matrix = path.getScreenCTM()
  if (!matrix || !measured) return undefined
  const {total, step} = measured
  const points: Sample[] = []
  for (let along = 0; ; along = Math.min(total, along + step)) {
    const local = path.getPointAtLength(along)
    const point = new DOMPoint(local.x, local.y).matrixTransform(matrix)
    points.push({x: point.x, y: point.y, along})
    if (along >= total) break
  }
  return {points, ...measured}
}

/** Each pair of neighbouring samples, in order. */
export function steps(points: readonly Sample[]): [Sample, Sample][] {
  const later = points.slice(1)
  return points.slice(0, -1).flatMap((a, index) => {
    const b = later[index]
    return b ? [[a, b] as [Sample, Sample]] : []
  })
}

/**
 * The straight run before the route's end: back from the end while the route stays on the line it ends on and heads
 * along it, within `straightTolerance` and `straightAngle`. That line is the path's own last `straightStep`, so a
 * reversal or bend shorter than the samples' spacing still sets it. A bend, a shallow arc into the line or a reversal
 * along it ends the run; where it ends between two samples is found by halving the interval between them on the path
 * itself (`path`), so the run is as long as drawn, not a sample's spacing longer. A route that ends where it was a
 * step before (doubling back on itself within it) has no straight run. It steps back from the end by the route's
 * sample step, so it reads only the run it measures, not the whole route.
 */
export function straightRun({total, scale, step: spacing}: Measured, path: SVGGeometryElement): number {
  if (total <= straightStep) return total
  const matrix = path.getScreenCTM()
  const at = (along: number) => {
    const local = path.getPointAtLength(Math.max(0, Math.min(total, along)))
    return matrix ? new DOMPoint(local.x, local.y).matrixTransform(matrix) : local
  }
  const end = at(total),
    before = at(total - straightStep)
  const length = Math.hypot(end.x - before.x, end.y - before.y)
  if (length === 0) return 0
  const direction = {x: (end.x - before.x) / length, y: (end.y - before.y) / length}
  // On the line, and heading along it toward the end: a short step back along the path stays on it.
  const straightAt = (along: number) => {
    const point = at(along),
      back = at(along - straightStep)
    const off = Math.abs((point.x - end.x) * direction.y - (point.y - end.y) * direction.x)
    const dx = point.x - back.x,
      dy = point.y - back.y,
      step = Math.hypot(dx, dy)
    const heading = step === 0 ? 1 : (dx * direction.x + dy * direction.y) / step
    return off <= straightTolerance * scale && heading >= Math.cos(straightAngle)
  }
  let inside = total
  for (let along = total - spacing; along > -spacing; along -= spacing) {
    const back = Math.max(0, along)
    if (back >= total - straightStep) continue
    if (straightAt(back)) {
      inside = back
      if (back === 0) break
      continue
    }
    // The run ends between `back` and the last straight step back: found to within `straightPrecision`.
    let [low, high] = [back, inside]
    while (high - low > straightPrecision) {
      const middle = (low + high) / 2
      if (straightAt(middle)) high = middle
      else low = middle
    }
    return total - high
  }
  return total
}
