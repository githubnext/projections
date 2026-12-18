// The facts the kit-routing projection records of each drawn route, from its sampled course (page.mjs): its turns, its
// course length and where it crosses the other routes of its drawing, by the kit's own crossing rule.
import {polylineCrossings} from '@githubnext/projections-renderer-kit'
import {headingNoise, lengthStep, quarterTurn} from './constants.mjs'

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

/**
 * How many times each drawn arrow crosses the others of its drawing, by key: the kit's `polylineCrossings`, which
 * counts neither touching nor running together. A relationship drawn on another's arrow (`mergedInto`) is that arrow.
 */
export function crossings(routes) {
  const arrows = routes.filter(route => route.mergedInto === undefined)
  const counts = new Map(arrows.map(route => [route.key, 0]))
  for (let i = 0; i < arrows.length; i++) {
    for (let j = i + 1; j < arrows.length; j++) {
      const a = arrows[i],
        b = arrows[j]
      if (a.drawing !== b.drawing) continue
      const found = polylineCrossings(a.points, b.points, sharedEnds(a, b)).length
      if (!found) continue
      counts.set(a.key, counts.get(a.key) + found)
      counts.set(b.key, counts.get(b.key) + found)
    }
  }
  return counts
}
