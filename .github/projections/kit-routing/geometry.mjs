// The facts the kit-routing projection records of each drawn route, from its sampled course (page.mjs): its turns, its
// course length and where it crosses the other routes of its drawing, by the kit's own crossing rule.
import {polylineCrossings} from '@githubnext/projections-renderer-kit'
import {headingNoise, lengthStep, quarterTurn, sharedRunCell, sharedRunSamples, sharedRunTolerance} from './constants.mjs'

/** A route's course length, rounded to `lengthStep`. */
export function courseLength(points) {
  let length = 0
  for (let index = 1; index < points.length; index++) {
    length += Math.hypot(points[index].x - points[index - 1].x, points[index].y - points[index - 1].y)
  }
  return Math.round(length / lengthStep) * lengthStep
}

/** The heading's change from one step to the next, in (-π, π]. */
function turnBetween(a, b) {
  const change = b - a
  if (change > Math.PI) return change - 2 * Math.PI
  if (change <= -Math.PI) return change + 2 * Math.PI
  return change
}

/**
 * How many quarter turns a route makes: its total turning, the heading's changes added up whichever way they turn, in
 * quarter turns. An S-bend is two; a straight route none. Consecutive changes the same way are one bend, however
 * gradual (a broad curve turns a little at every sample); a bend that turns less than `headingNoise` in all is the
 * samples' noise.
 */
export function turns(points) {
  const headings = []
  for (let index = 1; index < points.length; index++) {
    const dx = points[index].x - points[index - 1].x,
      dy = points[index].y - points[index - 1].y
    if (Math.hypot(dx, dy) > 0) headings.push(Math.atan2(dy, dx))
  }
  let turning = 0
  let bend = 0
  for (let index = 1; index < headings.length; index++) {
    const change = turnBetween(headings[index - 1], headings[index])
    if (change !== 0 && Math.sign(change) !== Math.sign(bend)) {
      if (Math.abs(bend) >= headingNoise) turning += Math.abs(bend)
      bend = 0
    }
    bend += change
  }
  if (Math.abs(bend) >= headingNoise) turning += Math.abs(bend)
  return Math.round(turning / quarterTurn)
}

/** The ends two routes share a card at, which a crossing beside them doesn't count (as the kit's `routeCrossings`). */
function sharedEnds(a, b) {
  const ends = []
  if (a.from !== undefined && (a.from === b.from || a.from === b.to)) ends.push(a.points[0])
  if (a.to !== undefined && (a.to === b.from || a.to === b.to)) ends.push(a.points.at(-1))
  if (b.from !== undefined && (b.from === a.from || b.from === a.to)) ends.push(b.points[0])
  if (b.to !== undefined && (b.to === a.from || b.to === a.to)) ends.push(b.points.at(-1))
  return ends
}

const cellOf = value => Math.floor(value / sharedRunCell)
// Each route's segments by the cells they reach within `sharedRunTolerance`, kept while its samples live.
const grids = new WeakMap()

function gridOf(points) {
  let grid = grids.get(points)
  if (grid) return grid
  grid = new Map()
  for (let index = 0; index + 1 < points.length; index++) {
    const p = points[index],
      q = points[index + 1]
    for (let x = cellOf(Math.min(p.x, q.x) - sharedRunTolerance); x <= cellOf(Math.max(p.x, q.x) + sharedRunTolerance); x++) {
      for (let y = cellOf(Math.min(p.y, q.y) - sharedRunTolerance); y <= cellOf(Math.max(p.y, q.y) + sharedRunTolerance); y++) {
        const key = `${x},${y}`
        const segments = grid.get(key)
        if (segments) segments.push(index)
        else grid.set(key, [index])
      }
    }
  }
  grids.set(points, grid)
  return grid
}

/** Where along `points` (a sample's index plus a fraction of the next segment) lies nearest `point`, if it is within `sharedRunTolerance`. */
function positionNear(points, point) {
  let best
  let nearest = sharedRunTolerance
  for (const index of gridOf(points).get(`${cellOf(point.x)},${cellOf(point.y)}`) ?? []) {
    const p = points[index],
      q = points[index + 1]
    const dx = q.x - p.x,
      dy = q.y - p.y
    const length = dx * dx + dy * dy
    const t = length ? Math.max(0, Math.min(1, ((point.x - p.x) * dx + (point.y - p.y) * dy) / length)) : 0
    const distance = Math.hypot(point.x - (p.x + dx * t), point.y - (p.y + dy * t))
    if (distance <= nearest) {
      nearest = distance
      best = index + t
    }
  }
  return best
}

/** The point at `position` along `points` (a sample's index plus a fraction of the next segment). */
function pointAt(points, position) {
  const index = Math.floor(position),
    t = position - index
  const p = points[index],
    q = points[index + 1]
  return q && t > 0 ? {x: p.x + (q.x - p.x) * t, y: p.y + (q.y - p.y) * t} : p
}

/** The course of `points` from one position along it to another, either way: its ends and the samples between. */
function course(points, from, to) {
  const result = [pointAt(points, from)]
  if (to >= from) {
    for (let index = Math.floor(from) + 1; index < to; index++) result.push(points[index])
  } else {
    for (let index = Math.ceil(from) - 1; index > to; index--) result.push(points[index])
  }
  if (to !== from) result.push(pointAt(points, to))
  return result
}

/**
 * Route `b`'s samples with every stretch that runs along route `a` (at least `sharedRunSamples` in a row, each within
 * `sharedRunTolerance` of it) replaced by `a`'s own course between the stretch's ends. Each route is sampled at its own spacing along its own
 * length, so along a run two routes share their sampled courses zigzag across each other by a fraction of a unit, and
 * every zig would count as a crossing. On one course, the kit counts the run as a crossing once, and only where the
 * routes part on opposite sides from the ones they came from.
 */
function alongside(a, b) {
  const positions = b.map(point => positionNear(a, point))
  if (positions.every(position => position === undefined)) return b
  const result = []
  for (let index = 0; index < b.length;) {
    if (positions[index] === undefined) {
      result.push(b[index])
      index++
      continue
    }
    let last = index
    while (last + 1 < b.length && positions[last + 1] !== undefined) last++
    if (last + 1 - index >= sharedRunSamples) result.push(...course(a, positions[index], positions[last]))
    else result.push(...b.slice(index, last + 1))
    index = last + 1
  }
  return result
}

/**
 * How many times each drawn arrow crosses the others of its drawing, by key: the kit's `polylineCrossings`, which
 * counts neither touching nor running together, with the runs two arrows share drawn on one course (`alongside`). A
 * relationship drawn on another's arrow (`mergedInto`) is that arrow.
 */
export function crossings(routes) {
  const arrows = routes.filter(route => route.mergedInto === undefined)
  const counts = new Map(arrows.map(route => [route.key, 0]))
  for (let i = 0; i < arrows.length; i++) {
    for (let j = i + 1; j < arrows.length; j++) {
      const a = arrows[i],
        b = arrows[j]
      if (a.drawing !== b.drawing) continue
      const found = polylineCrossings(a.points, alongside(a.points, b.points), sharedEnds(a, b)).length
      if (!found) continue
      counts.set(a.key, counts.get(a.key) + found)
      counts.set(b.key, counts.get(b.key) + found)
    }
  }
  return counts
}
