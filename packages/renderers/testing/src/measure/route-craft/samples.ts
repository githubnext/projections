// A route sampled along its length, in screen pixels.
import {coarsestSample, finestSample, sampleCount, straightAngle, straightPrecision, straightStep, straightTolerance} from './constants.js'

/** A point on a route, in screen pixels, and how far along the route it is, in drawing units. */
export interface Sample {
  x: number
  y: number
  /** How far along the route, in its drawing units. */
  along: number
}

/** A route's samples, its length in drawing units, the screen pixels per drawing unit, and the step between samples. */
export interface Sampled {
  points: Sample[]
  total: number
  scale: number
  step: number
}

/** Points along a path every 0.5 to 2 drawing units, in screen pixels. */
export function samplesOf(path: SVGGeometryElement): Sampled | undefined {
  const matrix = path.getScreenCTM()
  if (!matrix) return undefined
  const total = path.getTotalLength()
  const scale = Math.hypot(matrix.a, matrix.b) || 1
  const step = Math.max(finestSample, Math.min(coarsestSample, total / sampleCount))
  const points: Sample[] = []
  for (let along = 0; ; along = Math.min(total, along + step)) {
    const local = path.getPointAtLength(along)
    const point = new DOMPoint(local.x, local.y).matrixTransform(matrix)
    points.push({x: point.x, y: point.y, along})
    if (along >= total) break
  }
  return {points, total, scale, step}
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
 * step before (doubling back on itself within it) has no straight run.
 */
export function straightRun({points, total, scale}: Sampled, path: SVGGeometryElement): number {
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
  for (const point of points.toReversed()) {
    if (point.along >= total - straightStep) continue
    if (straightAt(point.along)) {
      inside = point.along
      continue
    }
    // The run ends between `point` and the last straight sample: found to within `straightPrecision`.
    let [low, high] = [point.along, inside]
    while (high - low > straightPrecision) {
      const middle = (low + high) / 2
      if (straightAt(middle)) high = middle
      else low = middle
    }
    return total - high
  }
  return total
}
