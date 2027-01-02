// The course index finds where one route runs along another drawn differently. It samples a route only where another
// comes near, and its answers are those of sampling every route whole, whatever it was asked before.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {courseIndex, hidingLength} from '../dist/routes/courses.js'
import {lineSpline, joinSplines, sampleSpline} from '../dist/splines.js'

/** The routes drawn differently that `key`'s runs along for more than `hidingLength`, sampling every route whole. */
function reference(routes, drawing, key) {
  const touching = 2
  const spacing = 2
  const samples = new Map([...routes].map(([other, route]) => [other, route.length ? sampleSpline(route, spacing) : []]))
  const runs = new Map()
  const hidden = new Set()
  for (const point of samples.get(key)) {
    const near = new Set()
    for (const [other, points] of samples) {
      if (other === key || drawing(other) === drawing(key)) continue
      if (points.some(each => (each.x - point.x) ** 2 + (each.y - point.y) ** 2 < touching ** 2)) near.add(other)
    }
    for (const other of runs.keys()) if (!near.has(other)) runs.delete(other)
    for (const other of near) {
      runs.set(other, (runs.get(other) ?? 0) + spacing)
      if (runs.get(other) > hidingLength) hidden.add(other)
    }
  }
  return hidden
}

/** A route through `points`, one straight segment between each two. */
const route = (...points) =>
  points.slice(1).reduce((spline, point, index) => joinSplines(spline, lineSpline(points[index], point)), lineSpline(points[0], points[1]))
const p = (x, y) => ({x, y})

/** Long routes far apart for most of their length, meeting on short stretches, as a wide layout's routes do. */
function routes() {
  return new Map([
    ['a', route(p(0, 0), p(4000, 0), p(4000, 30), p(8000, 30))],
    ['b', route(p(3900, 0.5), p(4100, 0.5), p(4100, 900))],
    ['c', route(p(7900, 31), p(8000, 31), p(8000, 2000))],
    ['d', route(p(0, 1000), p(8000, 1000))],
    ['e', route(p(2000, -1), p(2005, -1))],
    ['f', route(p(4000, 10), p(4000, 16))],
  ])
}
const drawing = key => (key === 'd' ? 'a' : key)

test('along finds what sampling every route whole finds, near or far, long or short', () => {
  const all = routes()
  const index = courseIndex(drawing)
  for (const [key, spline] of all) index.set(key, spline)
  for (const key of all.keys()) {
    assert.deepEqual(new Set(index.along(key)), reference(all, drawing, key), key)
  }
  assert.deepEqual(index.along('a'), ['b', 'c'], 'a runs along b, then c; never d, drawn alike, or e and f, too short')
})

test("along's answer doesn't depend on which routes were asked about before", () => {
  const all = routes()
  const answers = orders =>
    orders.map(order => {
      const index = courseIndex(drawing)
      for (const [key, spline] of all) index.set(key, spline)
      return order.map(key => [key, index.along(key)])
    })
  const keys = [...all.keys()]
  const [forward, backward] = answers([keys, keys.toReversed()])
  assert.deepEqual(Object.fromEntries(forward), Object.fromEntries(backward))
})

test('a route set again is indexed where it now runs', () => {
  const all = routes()
  const index = courseIndex(drawing)
  for (const [key, spline] of all) index.set(key, spline)
  assert.deepEqual(index.along('a'), ['b', 'c'])
  index.set('b', route(p(3900, 500), p(4100, 500)))
  assert.deepEqual(index.along('a'), ['c'])
  index.set('b', [])
  assert.deepEqual(index.along('b'), [])
})
