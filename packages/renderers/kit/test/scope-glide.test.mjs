import {test} from 'node:test'
import assert from 'node:assert/strict'
import {arrivalPresence, departureFrames, departurePresence, glideFrames, planGlide} from '../dist/scope-glide.js'
import {glideMixes, waitingFrames, waitingPresence} from '../dist/glide-reveal.js'
import {shownBands} from '../dist/glide-cover.js'
import {viewChangeDuration} from '../dist/graph-canvas/view-change.js'
import {glideKeyframes} from '../dist/constants.js'

// A page's view change: a list whose second item the new view shows above its third, and what each block does.

const box = (y, height = 40) => ({x: 0, y, width: 300, height})

test('a block moves from where it was relative to the block it sits in; what it holds moves with it', () => {
  const {steps, travel, duration} = planGlide([
    {key: 'list', was: box(0, 80), now: box(0, 120)},
    {key: 'first', parent: 'list', was: box(0), now: box(0)},
    {key: 'shown', parent: 'list', now: box(40)},
    {key: 'third', parent: 'list', was: box(40), now: box(80)},
    {key: 'third-label', parent: 'third', was: box(50, 20), now: box(90, 20)},
  ])
  assert.deepEqual(
    steps.map(({key, offset, arrives}) => ({key, offset, arrives})),
    [
      {key: 'shown', offset: {x: 0, y: 0}, arrives: true},
      {key: 'third', offset: {x: 0, y: -40}, arrives: false},
    ],
  )
  assert.equal(travel, 40)
  assert.equal(duration, viewChangeDuration(40))
})

test('a block shown inside one that arrives arrives with it; one the fold presented opens out of it', () => {
  const {steps} = planGlide([
    {key: 'section', now: box(200, 100)},
    {key: 'row', parent: 'section', now: box(220)},
    {key: 'opened', now: box(400), from: box(100)},
  ])
  assert.deepEqual(
    steps.map(({key, offset, opens}) => ({key, offset, opens})),
    [
      {key: 'section', offset: {x: 0, y: 0}, opens: false},
      {key: 'opened', offset: {x: 0, y: -300}, opens: true},
    ],
  )
})

test("a glide's frames start where the block was, ease to where it is and fade an arrival in late", () => {
  const moving = {key: 'row', offset: {x: 0, y: -40}, arrives: false, opens: false}
  const frames = glideFrames(moving, 500)
  assert.equal(frames.length, glideKeyframes + 1)
  assert.ok(Math.abs(frames[0].y + 40) < 1e-3, 'starts at its old place')
  assert.deepEqual(frames.at(-1), {offset: 1, x: 0, y: 0, opacity: 1})
  for (let index = 1; index < frames.length; index += 1) assert.ok(frames[index].y >= frames[index - 1].y, 'never turns back')
  // It leaves at once and slows to a stop: the first steps cover more than the last.
  assert.ok(frames[1].y - frames[0].y > frames.at(-1).y - frames.at(-2).y)
  const arriving = glideFrames({key: 'new', offset: {x: 0, y: 0}, arrives: true, opens: false}, 500, 0.8)
  assert.equal(arriving[0].opacity, 0)
  assert.equal(arriving.at(-1).opacity, 0.8)
  assert.equal(arrivalPresence(0.3, false), 0, 'an arrival without a fold waits until the rest has moved')
  assert.ok(arrivalPresence(0.3, true) > 0, 'one opening out of a fold fades in as it leaves it')
})

test('an arrival made to wait (`waitingFrames`) stays hidden through that frame, then fades in fully by the end', () => {
  const mixes = glideMixes(500)
  const shows = mixes[18]
  const step = {key: 'row', offset: {x: 0, y: 0}, arrives: true, opens: false}
  const frames = waitingFrames(glideFrames(step, 500), 500, shows, 1)
  assert.ok(
    frames.slice(0, 19).every(frame => frame.opacity === 0),
    'hidden until the frame it may show at',
  )
  assert.ok(frames[19].opacity > 0 && frames[19].opacity < 1, 'then fading in')
  assert.equal(frames.at(-1).opacity, 1)
  assert.equal(waitingPresence(0.99, 1), 0, 'one that may show only at the end waits for it')
  assert.equal(waitingPresence(1, 1), 1)
})

test('an arrival that may show only at the end stays hidden between the last two frames, as a player interpolates them', () => {
  const step = {key: 'row', offset: {x: 0, y: 0}, arrives: true, opens: false}
  const frames = waitingFrames(glideFrames(step, 500), 500, 1, 1)
  // Linear interpolation between the frames around `offset`, as the Web Animations API plays them: at a frame written
  // twice, the first until it is reached.
  const opacityAt = offset => {
    const after = frames.findIndex(frame => frame.offset >= offset)
    const [from, to] = [frames[after - 1], frames[after]]
    if (!from || to.offset === from.offset) return to.opacity
    return from.opacity + ((to.opacity - from.opacity) * (offset - from.offset)) / (to.offset - from.offset)
  }
  const last = (glideKeyframes - 1) / glideKeyframes
  for (const offset of [last, (last + 1) / 2, 0.999]) assert.equal(opacityAt(offset), 0, `hidden at ${offset}`)
  assert.equal(frames.at(-1).opacity, 1, 'whole as it lands')
})

test("a departure's frames fade it out where it was, early, as an arrival fades in late; one closing into a fold goes in", () => {
  const frames = departureFrames(box(40), undefined, 500)
  assert.equal(frames.length, glideKeyframes + 1)
  assert.deepEqual(frames[0], {offset: 0, x: 0, y: 0, opacity: 1, mix: 0})
  assert.deepEqual(frames.at(-1), {offset: 1, x: 0, y: 0, opacity: 0, mix: 1})
  for (let index = 1; index < frames.length; index += 1) assert.ok(frames[index].opacity <= frames[index - 1].opacity, 'never comes back')
  assert.equal(departurePresence(0.7, false), 0, 'gone before the rest lands')
  assert.equal(departurePresence(0.3, false), arrivalPresence(0.7, false), 'an arrival played backwards')
  const closing = departureFrames(box(40), box(0, 0), 500)
  assert.ok(Math.abs(closing.at(-1).y + 40) < 1e-9, 'it goes into its fold')
  assert.equal(closing.at(-1).opacity, 0, 'gone into it')
  assert.ok(
    closing.some(frame => frame.opacity > 0 && frame.opacity < 1),
    'fading on the way',
  )
})

test('a block that moves itself is carried by the block it sits in, and no further', () => {
  const {steps} = planGlide([
    {key: 'page', was: box(0, 400), now: box(40, 400)},
    {key: 'canvas', parent: 'page', was: box(0, 300), now: box(200, 300), own: true},
  ])
  assert.deepEqual(
    steps.map(({key, offset}) => ({key, offset})),
    [{key: 'page', offset: {x: 0, y: -40}}],
  )
})

test('what arrives or leaves shows only what a row sliding past it never covers, at every moment, and leaving draws arriving backwards', () => {
  // A row 30 px tall arrives where a row below slides 90 px down past it, from just under its top.
  const block = {box: box(30, 30), offset: {x: 0, y: 0}}
  const mover = {box: box(120, 30), offset: {x: 0, y: -90}}
  const mixes = glideMixes(500)
  const arriving = shownBands(block, [mover], mixes, true)
  const leaving = shownBands(block, [{...mover, box: box(30, 30), offset: {x: 0, y: 90}}], mixes.map(mix => 1 - mix).toReversed(), false)
  assert.ok(arriving && leaving)
  // The shown stretches, and the mover, between each two frames as a player interpolates them.
  const between = (a, b, t) => a + (b - a) * t
  for (let index = 0; index + 1 < mixes.length; index += 1) {
    for (const t of [0, 0.25, 0.5, 0.75]) {
      const mix = between(mixes[index], mixes[index + 1], t)
      const top = mover.box.y + mover.offset.y * (1 - mixes[index]) + mover.offset.y * (mixes[index] - mix)
      for (const [from, to] of arriving[index].map((band, slot) => [band, arriving[index + 1][slot]])) {
        const [shownTop, shownBottom] = [between(from[0], to[0], t), between(from[1], to[1], t)].map(px => px + block.box.y)
        const shared = Math.min(shownBottom, top + 30, 60) - Math.max(shownTop, top, 30)
        assert.ok(shared < 1e-6, `drawn under the row at ${mix.toFixed(3)} by ${shared}`)
      }
    }
  }
  const inside = bands => bands.reduce((sum, [top, bottom]) => sum + Math.max(0, Math.min(bottom, 30) - Math.max(top, 0)), 0)
  assert.ok(inside(arriving[0]) < 1e-3, 'hidden while the row is still to pass')
  assert.deepEqual(arriving.at(-1).filter(([top, bottom]) => top <= 0 && bottom >= 30).length, 1, 'whole as it lands')
  const rounded = frames => frames.map(bands => bands.map(band => band.map(px => Math.round(px * 1e6) / 1e6)))
  assert.deepEqual(rounded(leaving.toReversed()), rounded(arriving), 'leaving draws the frames arriving does, backwards')
  assert.equal(shownBands(block, [{box: box(200, 30), offset: {x: 0, y: 40}}], mixes, true), undefined, 'nothing passes over it')
})
