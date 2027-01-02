import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  carrySquare,
  followEndpoints,
  morphRoute,
  pathSpline,
  roundedSpline,
  routesMorph,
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

/** Points evenly spaced along a chain of cubic segments, by length: where two drawings of a route can be compared. */
function along(route, count = 64) {
  const flat = [route[0]]
  for (let index = 0; index + 3 < route.length; index += 3) {
    const [p, c1, c2, q] = route.slice(index, index + 4)
    for (let step = 1; step <= 32; step++) {
      const t = step / 32,
        u = 1 - t
      const mixed = key => u * u * u * p[key] + 3 * u * u * t * c1[key] + 3 * u * t * t * c2[key] + t * t * t * q[key]
      flat.push({x: mixed('x'), y: mixed('y')})
    }
  }
  const lengths = [0]
  for (let index = 1; index < flat.length; index++) {
    lengths.push(lengths[index - 1] + Math.hypot(flat[index].x - flat[index - 1].x, flat[index].y - flat[index - 1].y))
  }
  const total = lengths.at(-1)
  return Array.from({length: count + 1}, (_, step) => {
    const at = (total * step) / count
    const index = Math.max(
      1,
      lengths.findIndex(length => length >= at),
    )
    const share = (at - lengths[index - 1]) / (lengths[index] - lengths[index - 1] || 1)
    return {
      x: flat[index - 1].x + (flat[index].x - flat[index - 1].x) * share,
      y: flat[index - 1].y + (flat[index].y - flat[index - 1].y) * share,
    }
  })
}

/** How far apart two drawings of a route are at most, comparing points the same share of the way along each. */
const apart = (one, other) => {
  const [a, b] = [along(one), along(other)]
  return Math.max(...a.map((point, index) => Math.hypot(point.x - b[index].x, point.y - b[index].y)))
}

test('a square route leaves and lands as it rests: the frames beside either end of a move draw its jogs the same way', () => {
  // A narrow jog, drawn at rest as one clean S across most of a turn's length (`smoothRoute`): the standard drawing
  // turns it in two tight corners instead, so a move drawn that way changed its shape in its first and last frames.
  const before = course([0, 0], [0, 150], [12, 150], [12, 300])
  const after = course([0, 0], [0, 170], [24, 170], [24, 300])
  assert.ok(routesMorph(before, after))
  for (const [mix, rest] of [
    [0.001, before],
    [0.999, after],
  ]) {
    const frame = morphRoute(before, after, mix)
    assert.ok(apart(frame, rest) < 0.5, `the frame ${mix} of the way is ${apart(frame, rest).toFixed(2)} apart from the route at rest`)
  }
  // Every frame drawn at a route's own corners is that route at rest, whatever its jogs.
  for (const rest of [
    before,
    course([0, 0], [0, 100], [200, 100], [200, 300]),
    course([0, 0], [0, 60], [30, 60], [30, 160], [-50, 160], [-50, 300]),
    smoothRoute(
      [
        {x: 0, y: 0},
        {x: 0, y: 120},
        {x: 8, y: 120},
        {x: 8, y: 200},
      ],
      down,
      {lead: false},
    ),
  ]) {
    const square = squareRoute(rest)
    assert.ok(square, splinePath(rest))
    assert.ok(apart(square.draw(square.corners), rest) < 0.5, `${splinePath(rest)} drawn again at its corners moves`)
  }
  // Carried a hair with its cards (a card scaling as it fades in, say), it keeps its shape too.
  const carried = carrySquare(squareRoute(before), {x: 0.01, y: 0}, {x: 0.01, y: 0})
  assert.ok(apart(carried, before) < 0.5, `carried, it is ${apart(carried, before).toFixed(2)} apart from the route at rest`)
})

test('control: a move between a wave and a jog drawn in quarter turns keeps standard frames, so it leaves the wave a little off', () => {
  // The exception to leaving and landing as a route rests: one end draws its narrow jog as a wave (`smoothRoute`), the
  // other draws a narrow jog with quarter turns (`roundedSpline`), so every frame is drawn the standard way. Measured
  // at 2.47 units off the wave in the first frame, where two waves leave it by 0.01. If a change closes this gap, narrow
  // the scope switches guide and the changelog back to "every frame", and tighten this control.
  const wave = course([0, 0], [0, 150], [12, 150], [12, 300])
  const quarters = roundedSpline([
    {x: 0, y: 0},
    {x: 0, y: 170},
    {x: 24, y: 170},
    {x: 24, y: 300},
  ])
  const waves = course([0, 0], [0, 170], [24, 170], [24, 300])
  assert.ok(routesMorph(wave, quarters) && routesMorph(wave, waves))
  const mixed = apart(morphRoute(wave, quarters, 0.001), wave)
  assert.ok(mixed > 1 && mixed < 3, `the mixed move's first frame is ${mixed.toFixed(2)} off the wave at rest`)
  assert.ok(squareRoute(morphRoute(wave, quarters, 0.001)), 'its frames are square')
  assert.ok(apart(morphRoute(wave, quarters, 0.999), quarters) < 0.5, 'it lands on the quarter turns at rest')
  const same = apart(morphRoute(wave, waves, 0.001), wave)
  assert.ok(same < 0.5, `a move between two waves leaves the wave ${same.toFixed(2)} off`)
})

test('a moving frame copied (as a view change shifts the drawing) reads back with its lead-in, and draws as it did', () => {
  // A jog of 12 whose last run leaves it less room than a turn, and a run of a few units before the lead-in.
  const [move] = cornerMorphs(course([0, 0], [0, 150], [12, 150], [12, 177]), course([0, 0], [0, 140], [12, 140], [12, 177]))
  const frame = move.at(0.5)
  // A copy is a new chain the kit has never drawn: it is read from its points alone.
  const copy = frame.map(point => ({...point}))
  const [drawn, read] = [squareRoute(frame), squareRoute(copy)]
  assert.ok(drawn && read, splinePath(copy))
  assert.equal(read.lead, drawn.lead, 'its lead-in')
  assert.ok(apart(read.draw(read.corners), copy) < 0.5, `drawn again, it is ${apart(read.draw(read.corners), copy).toFixed(2)} apart`)
})

test('a jog widening past the narrowest a frame draws as a wave never moves the turn before it in one step', () => {
  const frame = shift =>
    squareSpline(
      [
        {x: 0, y: 0},
        {x: 0, y: 100},
        {x: 100, y: 100},
        {x: 100, y: 120},
        {x: 100 + shift, y: 120},
        {x: 100 + shift, y: 200},
      ],
      7,
      true,
    )
  let most = 0
  for (let shift = 0.5; shift < 3; shift += 0.001) most = Math.max(most, apart(frame(shift), frame(shift + 0.001)))
  assert.ok(most < 0.1, `a thousandth of a unit wider, the route moves ${most.toFixed(3)}`)
})

test('a moving frame of a route with two waves, copied, reads back and draws as it did', () => {
  const [move] = cornerMorphs(
    course([0, 0], [0, 100], [8, 100], [8, 132], [108, 132], [108, 300]),
    course([0, 0], [0, 110], [8, 110], [8, 140], [108, 140], [108, 300]),
  )
  const copy = move.at(0.5).map(point => ({...point}))
  const read = squareRoute(copy)
  assert.ok(read, `read back: ${splinePath(copy)}`)
  assert.ok(apart(read.draw(read.corners), copy) < 0.5, `drawn again, it is ${apart(read.draw(read.corners), copy).toFixed(2)} apart`)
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
