// Card boxes as obstacles: the clearance arrows keep from them.
import type {ArrowBox, Point} from '../edge-arrows.js'
import {obstacleWork} from './obstacle-work.js'
import {clearance} from '../constants.js'
export {clearance} from '../constants.js'

export function contains(box: ArrowBox, point: Point, pad = 0): boolean {
  return point.x > box.x - pad && point.x < box.x + box.width + pad && point.y > box.y - pad && point.y < box.y + box.height + pad
}

/**
 * Whether any of `points` (a route's samples) lies inside any of `boxes`, `pad` outside its edges (`contains`). The
 * points are sorted across once, and each box tests only those that lie within its sides, found by binary search, so a
 * route checked against hundreds of cards tests each sample against the few cards it is level with rather than every
 * card: sample a route once and check it here, never once a card.
 */
export function anyInside(points: readonly Point[], boxes: readonly ArrowBox[], pad = 0): boolean {
  const sorted = points.toSorted((a, b) => a.x - b.x)
  // The first sorted point right of `x`.
  const firstRightOf = (x: number) => {
    let [low, high] = [0, sorted.length]
    while (low < high) {
      const middle = (low + high) >>> 1
      if ((sorted[middle]?.x ?? Number.POSITIVE_INFINITY) > x) high = middle
      else low = middle + 1
    }
    return low
  }
  return boxes.some(box => {
    obstacleWork.boxes++
    for (let index = firstRightOf(box.x - pad); index < sorted.length; index++) {
      const point = sorted[index]
      if (!point || point.x >= box.x + box.width + pad) return false
      obstacleWork.points++
      if (contains(box, point, pad)) return true
    }
    return false
  })
}

export function crossesBox(a: Point, b: Point, box: ArrowBox): boolean {
  if (a.x === b.x) {
    return (
      a.x > box.x - clearance &&
      a.x < box.x + box.width + clearance &&
      Math.max(a.y, b.y) > box.y - clearance &&
      Math.min(a.y, b.y) < box.y + box.height + clearance
    )
  }
  return (
    a.y > box.y - clearance &&
    a.y < box.y + box.height + clearance &&
    Math.max(a.x, b.x) > box.x - clearance &&
    Math.min(a.x, b.x) < box.x + box.width + clearance
  )
}

export function outward(box: ArrowBox, x: number, y: number): [number, number] {
  const centerX = box.x + box.width / 2
  const centerY = box.y + box.height / 2
  return Math.abs(x - centerX) / box.width > Math.abs(y - centerY) / box.height ? [Math.sign(x - centerX), 0] : [0, Math.sign(y - centerY)]
}
