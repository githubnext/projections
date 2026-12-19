// node --test .github/projections/kit-routing/geometry.test.mjs
//
// Crossings are counted on each route's samples, read as page.mjs reads them: every route at its own spacing along its
// own length. Two routes that share a run lie on one course there, so the run counts once at most, as the kit counts it.
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {sampleSpacing} from './constants.mjs'
import {crossings} from './geometry.mjs'

const line = (from, to) => ({
  length: Math.hypot(to.x - from.x, to.y - from.y),
  at: t => ({x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t}),
})
const radius = 50
// A quarter circle about the origin, from (-50, 0) to (0, 50): the run both routes share.
const arc = {
  length: (Math.PI / 2) * radius,
  at: t => ({x: radius * Math.cos(Math.PI - (t * Math.PI) / 2), y: radius * Math.sin(Math.PI - (t * Math.PI) / 2)}),
}

/** A course of pieces sampled as page.mjs samples a drawn route: `ceil(length / sampleSpacing)` even steps along it. */
function sampled(pieces) {
  const total = pieces.reduce((sum, piece) => sum + piece.length, 0)
  const count = Math.max(1, Math.ceil(total / sampleSpacing))
  return Array.from({length: count + 1}, (_, index) => {
    let along = (total * index) / count
    for (const piece of pieces) {
      if (along <= piece.length) return piece.at(along / piece.length)
      along -= piece.length
    }
    return pieces.at(-1).at(1)
  })
}

const start = {x: -50, y: 0},
  end = {x: 0, y: 50}
const above = {x: 30, y: 20},
  below = {x: 30, y: 80}
/** Two routes that come into the shared run from either side of it and leave it to the given points. */
function pair(aLeaves, bLeaves) {
  return [
    {key: 'a', from: 'p', to: 'q', drawing: 0, points: sampled([line({x: -80, y: -30}, start), arc, line(end, aLeaves)])},
    {key: 'b', from: 'r', to: 's', drawing: 0, points: sampled([line({x: -10, y: -40}, start), arc, line(end, bLeaves)])},
  ]
}

test('routes that share a run and part on the sides they came from do not cross', () => {
  assert.deepEqual(
    [...crossings(pair(below, above))],
    [
      ['a', 0],
      ['b', 0],
    ],
  )
})

test('routes that share a run and part on swapped sides cross once', () => {
  assert.deepEqual(
    [...crossings(pair(above, below))],
    [
      ['a', 1],
      ['b', 1],
    ],
  )
})

test('a route that starts just beside another and crosses it crosses it once, whichever is compared first', () => {
  const across = {key: 'across', from: 'p', to: 'q', drawing: 0, points: sampled([line({x: -20, y: 0}, {x: 20, y: 0})])}
  const up = {key: 'up', from: 'r', to: 's', drawing: 0, points: sampled([line({x: 0, y: 0.5}, {x: 0, y: -20})])}
  assert.deepEqual([...crossings([across, up])].toSorted(), [
    ['across', 1],
    ['up', 1],
  ])
  assert.deepEqual([...crossings([up, across])].toSorted(), [
    ['across', 1],
    ['up', 1],
  ])
})
