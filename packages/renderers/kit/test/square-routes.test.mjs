import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  carrySquare,
  followEndpoints,
  morphRoute,
  orthogonalSpline,
  pathSpline,
  routesMorph,
  sBend,
  smoothRoute,
  splinePath,
  squareRoute,
} from '../dist/index.js'

const {cornerMorphs} = await import('../dist/graph-transition/corner-morph.js')
const {squareSpline} = await import('../dist/routes/square-drawing.js')

const down = {x: 0, y: 1}
const course = (...points) =>
  smoothRoute(
    points.map(([x, y]) => ({x, y})),
    down,
  )
/** Every frame a move draws between, as a share of the way. */
const mixes = [0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9]

test('a square route morphs corner by corner: every frame is a square course, never a blend that cuts a corner', () => {
  // Straight down, then jogging right on the way down: blended point by point, the jog's run slants mid-move.
  const straight = course([0, 0], [0, 300])
  const jogged = course([0, 0], [0, 150], [120, 150], [120, 300])
  assert.ok(squareRoute(straight) && squareRoute(jogged))
  assert.ok(routesMorph(straight, jogged))
  for (const mix of mixes) {
    const frame = morphRoute(straight, jogged, mix)
    assert.ok(squareRoute(frame), `the frame ${mix} of the way is square: ${splinePath(frame)}`)
  }
})

test('a square route carried with its cards stays square and on both of them', () => {
  const route = course([0, 0], [0, 100], [200, 100], [200, 300])
  for (const [source, target] of [
    [
      {x: 40, y: 10},
      {x: -60, y: 30},
    ],
    [
      {x: 0, y: 0},
      {x: 150, y: 0},
    ],
  ]) {
    const carried = followEndpoints(route, source, target)
    assert.ok(squareRoute(carried), splinePath(carried))
    assert.deepEqual(carried[0], {x: source.x, y: source.y})
    const end = carried.at(-1)
    assert.ok(Math.hypot(end.x - (200 + target.x), end.y - (300 + target.y)) < 1e-6)
  }
  // One straight run whose ends move apart across it jogs halfway, square.
  const run = course([0, 0], [0, 300])
  const apart = followEndpoints(run, {x: 0, y: 0}, {x: 80, y: 0})
  assert.ok(squareRoute(apart), splinePath(apart))
})

test('two square routes no corner-by-corner morph carries are redrawn, never blended', () => {
  // One leaves its card downward, the other across: their runs don't line up.
  const downward = course([0, 0], [0, 100], [100, 100], [100, 200])
  const across = smoothRoute(
    [
      {x: 0, y: 0},
      {x: 50, y: 0},
      {x: 50, y: 200},
      {x: 100, y: 200},
    ],
    {x: 1, y: 0},
  )
  assert.ok(squareRoute(downward) && squareRoute(across))
  assert.equal(routesMorph(downward, across), false)
  assert.equal(morphRoute(downward, across, 0.3), downward)
  assert.equal(morphRoute(downward, across, 0.7), across)
})

test('path data as splinePath writes it reads back as its chain', () => {
  const route = course([0, 0], [0, 100], [80, 100], [80, 260])
  const read = pathSpline(splinePath(route))
  assert.equal(read.length, route.length)
  for (const [index, point] of route.entries()) assert.ok(Math.hypot(point.x - read[index].x, point.y - read[index].y) < 0.01)
  assert.deepEqual(pathSpline('M0,0 L0,30'), [
    {x: 0, y: 0},
    {x: 0, y: 10},
    {x: 0, y: 20},
    {x: 0, y: 30},
  ])
  assert.equal(pathSpline('M0,0 A5,5 0 0 1 10,10'), undefined)
  assert.equal(pathSpline('M0,0 L1e2,0').at(-1).x, 100, 'a number in exponent form is a number, not a command')
})

test('a route that leaves its card by the other face is redrawn, never moved through the card', () => {
  // Out of the bottom of a card 60 high, then out of its top: moved by its corners, its start would cross the card.
  const below = course([0, 30], [0, 130])
  const above = smoothRoute(
    [
      {x: 0, y: -30},
      {x: 0, y: -130},
    ],
    {x: 0, y: -1},
  )
  assert.ok(squareRoute(below) && squareRoute(above))
  assert.deepEqual(cornerMorphs(below, above), [])
  assert.equal(routesMorph(below, above), false)
})

test('a morph between a route with an arrowhead lead-in and one without draws the same frames either way round', () => {
  const corners = [
    {x: 0, y: 0},
    {x: 0, y: 100},
    {x: 100, y: 100},
    {x: 100, y: 125},
  ]
  const [led, unled] = [smoothRoute(corners, down), smoothRoute(corners, down, {lead: false})]
  assert.ok(squareRoute(led) && squareRoute(unled))
  const [forward] = cornerMorphs(led, unled)
  const [back] = cornerMorphs(unled, led)
  for (const mix of mixes) {
    const [one, other] = [forward.at(mix), back.at(1 - mix)]
    assert.equal(one.length, other.length, `${mix}: ${splinePath(one)} against ${splinePath(other)}`)
    for (const [index, point] of one.entries()) assert.ok(Math.hypot(point.x - other[index].x, point.y - other[index].y) < 1e-6)
  }
})

test('a route of three runs carried past what its middle run can hold for both ends detours, never reversing an end', () => {
  // Its source moves 500 down below its target: one middle run can't head both ends their ways.
  const square = squareRoute(course([0, 0], [0, 100], [200, 100], [200, 300]))
  const carried = carrySquare(square, {x: 0, y: 500}, {x: 0, y: 0})
  const {corners} = squareRoute(carried)
  assert.ok(corners[1].y > corners[0].y, `it leaves its source downward: ${splinePath(carried)}`)
  assert.ok(corners.at(-2).y < corners.at(-1).y, `it reaches its target downward: ${splinePath(carried)}`)
  assert.deepEqual(corners[0], {x: 0, y: 500})
  assert.deepEqual(corners.at(-1), {x: 200, y: 300})
})

test('a square route whose last stub ran into its lead-in as one segment keeps the lead-in while it moves', async () => {
  // A turn 21 units before its end: the 4-unit stub after it and the 17-unit lead-in are drawn as one last segment.
  const turned = course([0, 0], [0, 100], [60, 100], [60, 141])
  const [from, , , to] = turned.slice(-4)
  assert.equal(Math.round(Math.hypot(to.x - from.x, to.y - from.y)), 21)
  assert.equal(squareRoute(turned)?.lead, 17)
  // Moving from a straight route with its lead-in, every frame keeps one, so the arrowhead never takes the turn's place.
  const {joinSplines, lineSpline} = await import('../dist/index.js')
  const straight = joinSplines(lineSpline({x: 0, y: 0}, {x: 0, y: 124}), lineSpline({x: 0, y: 124}, {x: 0, y: 141}))
  assert.equal(squareRoute(straight)?.lead, 17)
  for (const mix of mixes) {
    const [start, , , end] = morphRoute(straight, turned, mix).slice(-4)
    assert.ok(Math.hypot(end.x - start.x, end.y - start.y) >= 17 - 0.5, `the lead-in ${mix} of the way`)
  }
})

test('a square morph that widens a detour into quarter turns is no wiggle; one that doubles back is', async () => {
  const {morphWiggles} = await import('../dist/graph-transition/quality.js')
  // Out right and back left in brief S's, into one S left: every frame two clean jogs, never turning back up.
  const detour = course([0, 0], [0, 60], [28, 60], [28, 260], [0, 260], [0, 300])
  const left = course([160, 0], [160, 265], [111, 265], [111, 300])
  assert.ok(cornerMorphs(detour, left).some(morph => !morphWiggles(detour, left, morph.at, mixes, {kinks: false})))
  // A frame running back up against the way both routes leave doubles back.
  const back = orthogonalSpline(
    [
      [0, 0],
      [0, 200],
      [100, 200],
      [100, 50],
      [200, 50],
      [200, 300],
    ].map(([x, y]) => ({x, y})),
  )
  assert.ok(squareRoute(back))
  assert.ok(morphWiggles(detour, left, () => back, [0.5], {kinks: false}))
})

/** Points along a chain of cubics, about every half unit. */
const sampled = spline => {
  const points = [spline[0]]
  for (let index = 0; index + 3 < spline.length; index += 3) {
    const [p, c1, c2, q] = spline.slice(index, index + 4)
    const hull = [p, c1, c2, q]
      .slice(1)
      .reduce((sum, point, at) => sum + Math.hypot(point.x - spline[index + at].x, point.y - spline[index + at].y), 0)
    const steps = Math.max(4, Math.ceil(hull * 2))
    for (let step = 1; step <= steps; step++) {
      const t = step / steps,
        u = 1 - t
      const mix = key => u * u * u * p[key] + 3 * u * u * t * c1[key] + 3 * u * t * t * c2[key] + t * t * t * q[key]
      points.push({x: mix('x'), y: mix('y')})
    }
  }
  return points
}
/**
 * How far apart two drawn routes are at most, up to `limit`: the farthest any point of either lies from the other, or
 * `limit` once some point has none of the other within it.
 */
const apart = (a, b, limit = 1) => {
  const cell = point => `${Math.floor(point.x / limit)},${Math.floor(point.y / limit)}`
  const farthest = (from, to) => {
    const grid = new Map()
    for (const point of to) grid.set(cell(point), [...(grid.get(cell(point)) ?? []), point])
    let most = 0
    for (const point of from) {
      const [column, row] = cell(point).split(',').map(Number)
      let nearest = limit
      for (const dx of [-1, 0, 1]) {
        for (const dy of [-1, 0, 1]) {
          for (const other of grid.get(`${column + dx},${row + dy}`) ?? []) {
            nearest = Math.min(nearest, Math.hypot(point.x - other.x, point.y - other.y))
          }
        }
      }
      most = Math.max(most, nearest)
    }
    return most
  }
  const [pa, pb] = [sampled(a), sampled(b)]
  return Math.max(farthest(pa, pb), farthest(pb, pa))
}

test('a jog grows out of a run and shrinks back into it continuously: no frame of a move jumps, either way', () => {
  const straight = course([0, 0], [0, 300])
  const jog = shift => course([0, 0], [0, 150], [shift, 150], [shift, 300])
  for (const [from, to] of [
    [straight, jog(6)],
    [jog(5.6), course([0, 0], [0, 160], [2.8, 160], [2.8, 300])],
    [straight, jog(30)],
    [jog(30), jog(50)],
  ]) {
    for (const [a, b] of [
      [from, to],
      [to, from],
    ]) {
      assert.ok(routesMorph(a, b))
      let previous = a
      for (let step = 1; step <= 100; step++) {
        const frame = morphRoute(a, b, step / 100)
        const gap = apart(previous, frame)
        assert.ok(gap < 1, `from ${splinePath(a)} to ${splinePath(b)}, ${step}% moves ${gap.toFixed(2)} from the frame before`)
        previous = frame
      }
    }
  }
})

test('a jog widens through two turns without a jump, however short the run beside it', () => {
  // A first or last run shorter than a turn: the S stays centered on the jog and meets the turns drawn past it.
  for (const corners of [
    shift => [
      {x: 0, y: 0},
      {x: 0, y: 8},
      {x: shift, y: 8},
      {x: shift, y: 300},
    ],
    shift => [
      {x: 0, y: 0},
      {x: 0, y: 260},
      {x: shift, y: 260},
      {x: shift, y: 290},
    ],
  ]) {
    let previous = squareSpline(corners(0), 17)
    for (let shift = 0.05; shift <= 60; shift += 0.05) {
      const frame = squareSpline(corners(shift), 17)
      const gap = apart(previous, frame)
      assert.ok(gap < 1, `at a shift of ${shift.toFixed(2)}: ${gap.toFixed(2)} from the shift before`)
      previous = frame
    }
  }
})

test('a route that rests with quarter turns for a small jog is read back as square, and carried square', () => {
  // A band too short beside the jog for a brief S keeps two quarter turns.
  const route = sBend({x: 0, y: 0}, {x: 10, y: 120}, down, {track: 100})
  assert.ok(squareRoute(route), `read back as square: ${splinePath(route)}`)
  const carried = followEndpoints(route, {x: 0, y: 0}, {x: 0, y: 10})
  assert.ok(squareRoute(carried), `carried, still square: ${splinePath(carried)}`)
})

test('a route that rests with quarter turns for a small jog, with room for a brief S, keeps its turns while it moves', () => {
  const route = orthogonalSpline(
    [
      {x: 0, y: 0},
      {x: 0, y: 150},
      {x: 12, y: 150},
      {x: 12, y: 300},
    ],
    {lead: 17, briefRoom: 0},
  )
  assert.equal(squareRoute(route)?.brief, false, `read back as quarter turns: ${splinePath(route)}`)
  const carried = followEndpoints(route, {x: 0, y: 0}, {x: 0, y: 20})
  assert.equal(squareRoute(carried)?.brief, false, `carried with its quarter turns: ${splinePath(carried)}`)
})
