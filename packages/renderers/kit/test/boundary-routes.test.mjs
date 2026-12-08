import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  arrowHeadLeadIn,
  arrowHeadLength,
  arrowHeadReach,
  boundaryAround,
  boundaryGutter,
  boundaryPadding,
  routeBoxEdge,
} from '../dist/index.js'
import {respectsBoundaries} from '../dist/edge-arrows/boundaries.js'

/** Points along an SVG path of M, L and C commands, about every `spacing` units. */
function samplePath(d, spacing = 1) {
  const tokens = d.match(/[MLC]|-?[\d.]+(?:e-?\d+)?/gu)
  const points = []
  let command,
    at = {x: 0, y: 0}
  const number = () => Number(tokens.shift())
  const point = () => ({x: number(), y: number()})
  while (tokens.length) {
    if (/[MLC]/u.test(tokens[0])) command = tokens.shift()
    if (command === 'M') {
      at = point()
      points.push(at)
    } else if (command === 'L') {
      const to = point()
      const steps = Math.max(1, Math.ceil(Math.hypot(to.x - at.x, to.y - at.y) / spacing))
      for (let step = 1; step <= steps; step++) {
        points.push({x: at.x + ((to.x - at.x) * step) / steps, y: at.y + ((to.y - at.y) * step) / steps})
      }
      at = to
    } else {
      const [c1, c2, to] = [point(), point(), point()]
      for (let step = 1; step <= 32; step++) {
        const t = step / 32,
          s = 1 - t
        points.push({
          x: s ** 3 * at.x + 3 * s ** 2 * t * c1.x + 3 * s * t ** 2 * c2.x + t ** 3 * to.x,
          y: s ** 3 * at.y + 3 * s ** 2 * t * c1.y + 3 * s * t ** 2 * c2.y + t ** 3 * to.y,
        })
      }
      at = to
    }
  }
  return points
}

/** How far back from its end a path runs straight, along the line it ends on. */
function straightEnd(points) {
  const end = points.at(-1),
    before = points.at(-2)
  const length = Math.hypot(end.x - before.x, end.y - before.y)
  const direction = {x: (end.x - before.x) / length, y: (end.y - before.y) / length}
  let run = 0
  for (let index = points.length - 1; index > 0; index--) {
    const point = points[index - 1]
    if (Math.abs((point.x - end.x) * direction.y - (point.y - end.y) * direction.x) > 0.05) break
    run = Math.hypot(point.x - end.x, point.y - end.y)
  }
  return run
}

// A board like a composed renderer's: an app on the left, its contracts in a column in the middle, each column in a
// dotted boundary with a heading, and a card under the contracts' heading that a route into the lower contract passes.
const app = {x: 0, y: 140, width: 200, height: 120}
const contracts = [
  {x: 320, y: 60, width: 240, height: 120},
  {x: 320, y: 240, width: 240, height: 120},
]
const heading = {width: 140, height: 16}
const boundaries = [boundaryAround([app], {heading}), boundaryAround(contracts, {heading})]

test('a boundary holds its members with room for a route and its arrowhead inside, and its heading above them', () => {
  const [around] = boundaries
  assert.equal(boundaryPadding, Math.ceil(arrowHeadReach + boundaryGutter))
  assert.equal(around.x, app.x - boundaryPadding)
  assert.equal(around.x + around.width, app.x + app.width + boundaryPadding)
  assert.ok(around.heading.y >= around.y && around.heading.y + around.heading.height + boundaryGutter <= app.y)
  assert.equal(boundaryAround([]), undefined)
})

test('the shaft runs straight into its arrowhead for at least the head’s length: no bend right behind the head', () => {
  assert.equal(arrowHeadLeadIn, arrowHeadLength)
  for (const style of ['curved', 'orthogonal']) {
    for (const target of contracts) {
      const routed = routeBoxEdge(app, target, [contracts.find(other => other !== target)], {style, boundaries})
      assert.ok(!('blocked' in routed))
      const straight = straightEnd(samplePath(routed.d))
      assert.ok(straight >= arrowHeadLeadIn - 0.01, `${style}: straight for ${straight.toFixed(1)}`)
    }
  }
})

test('with boundaries, a route crosses outlines only to leave and enter, off their corners, never along one or over a heading', () => {
  const own = new Set(boundaries)
  for (const style of ['curved', 'orthogonal']) {
    for (const [index, target] of contracts.entries()) {
      const others = [contracts[1 - index]]
      const kept = routeBoxEdge(app, target, others, {style, boundaries})
      assert.ok(respectsBoundaries(samplePath(kept.d, 2), boundaries, own), `${style} into contract ${index}`)
    }
  }
  // Round a boundary that holds neither end rather than through it.
  const below = {x: 0, y: 520, width: 200, height: 80}
  const kept = routeBoxEdge(contracts[1], below, [app], {style: 'orthogonal', boundaries})
  assert.ok(respectsBoundaries(samplePath(kept.d, 2), boundaries, new Set([boundaries[1]])))
})

test('without boundaries, a route round a card runs along a tight outline drawn round it; with them, a gutter off it', () => {
  // A source and target either side of a card whose boundary is drawn as tightly as the router's clearance.
  const from = {x: 0, y: 0, width: 120, height: 60}
  const to = {x: 0, y: 260, width: 120, height: 60}
  const middle = {x: -40, y: 120, width: 200, height: 60}
  const tight = [boundaryAround([middle], {padding: 12})]
  const plain = routeBoxEdge(from, to, [middle], {style: 'orthogonal'})
  assert.ok(!respectsBoundaries(samplePath(plain.d, 2), tight, new Set()))
  const kept = routeBoxEdge(from, to, [middle], {style: 'orthogonal', boundaries: tight})
  assert.ok(respectsBoundaries(samplePath(kept.d, 2), tight, new Set()))
})

test('the positional arguments still route as before, and an options object takes them all', () => {
  const positional = routeBoxEdge(app, contracts[0], [contracts[1]], 'orthogonal', {}, 1)
  const options = routeBoxEdge(app, contracts[0], [contracts[1]], {style: 'orthogonal', outset: 1})
  assert.deepEqual(options, positional)
})

test('a heading wider than its members widens the outline, and one outside its outline is still kept to', () => {
  const narrow = boundaryAround([{x: 0, y: 0, width: 20, height: 40}], {heading: {width: 140, height: 16}})
  assert.ok(narrow.heading.x + narrow.heading.width < narrow.x + narrow.width, 'the heading inside its outline')
  // A heading drawn outside its outline (not by boundaryAround): a route crossing only the heading is refused.
  const outside = {x: 0, y: 0, width: 50, height: 50, heading: {x: 80, y: 10, width: 60, height: 16}}
  const down = Array.from({length: 40}, (_, index) => ({x: 100, y: -20 + index * 4}))
  assert.equal(respectsBoundaries(down, [outside], new Set()), false)
})

test('a route clears a card its straight lead-in into the head would cross, not only its curve', () => {
  const source = {x: -40, y: -20, width: 40, height: 40}
  const target = {x: 50, y: -100, width: 100, height: 40}
  const card = {x: 90, y: -145, width: 20, height: 24}
  const routed = routeBoxEdge(source, target, [card], {ports: {start: {x: 0, y: 0}, end: {x: 100, y: -100}}, outset: 0})
  const arrow = 'blocked' in routed ? routed.least : routed
  const inside = samplePath(arrow.d, 0.25).filter(
    point => point.x > card.x && point.x < card.x + card.width && point.y > card.y && point.y < card.y + card.height,
  )
  assert.deepEqual(inside, [])
})

test('facing ports on one line closer than a lead-in and head join with a straight shaft', () => {
  const source = {x: 60, y: 10, width: 40, height: 40}
  const target = {x: 118, y: 10, width: 40, height: 40}
  const routed = routeBoxEdge(source, target, [], {ports: {start: {x: 100, y: 30}, end: {x: 118, y: 30}}, outset: 0})
  const points = samplePath(routed.d, 0.25)
  assert.ok(
    points.every(point => Math.abs(point.y - 30) < 1e-9 && point.x >= 100 && point.x <= 118),
    routed.d,
  )
  assert.deepEqual(routed.base, {x: 118 - arrowHeadLength, y: 30})
})
