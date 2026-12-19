// Whether two drawings of a route are one: the same course and ports, or the same but for a track (see `heldRoutes`).
import type {RoutePorts} from '../layout.js'
import type {Spline} from '../splines.js'
import {pixelTolerance, trackSpacing} from '../constants.js'
import {samePoint} from '../tolerance.js'

/** Whether two numbers are the same one: closer than `pixelTolerance`. */
export const sameNumber = (a: number, b: number) => Math.abs(a - b) < pixelTolerance

/** Whether two routes run the same course, point for point. */
export function sameRoute(a: Spline, b: Spline): boolean {
  return (
    a.length === b.length &&
    a.every((point, index) => {
      const other = b[index]
      return other !== undefined && samePoint(point, other)
    })
  )
}

/**
 * Whether two routes leave and enter their cards at the same ports and bend alike (an S's band and track), or neither
 * has ports. A route without a track sits on its band's middle, as one with track 0 does.
 */
export function samePorts(a: RoutePorts | undefined, b: RoutePorts | undefined): boolean {
  if (!a || !b) return a === b
  const sameBend = () => {
    if (!a.bend || !b.bend) return a.bend === b.bend
    return sameNumber(a.bend[0], b.bend[0]) && sameNumber(a.bend[1], b.bend[1])
  }
  return samePoint(a.from, b.from) && samePoint(a.to, b.to) && sameBend() && sameNumber(a.track ?? 0, b.track ?? 0)
}

/**
 * Whether two routes run one course but for a track: point for point, none farther from the other than `trackSpacing`
 * either way, as two drawings of one route whose run or jog took a neighbouring track do.
 */
export function withinATrack(a: Spline, b: Spline): boolean {
  const near = (x: number, y: number) => Math.abs(x - y) <= trackSpacing + pixelTolerance
  return (
    a.length === b.length &&
    a.every((point, index) => {
      const other = b[index]
      return other !== undefined && near(point.x, other.x) && near(point.y, other.y)
    })
  )
}

/** Whether two routes leave and enter their cards at the same ports and bend alike but for a track (see `samePorts`). */
export function portsWithinATrack(a: RoutePorts | undefined, b: RoutePorts | undefined): boolean {
  if (!a || !b) return a === b
  return samePorts({...a, track: 0}, {...b, track: 0}) && Math.abs((a.track ?? 0) - (b.track ?? 0)) <= trackSpacing + pixelTolerance
}
