import {test} from 'node:test'
import assert from 'node:assert/strict'
import {arrivalPresence, departureFrames, departurePresence, glideFrames, planGlide} from '../dist/scope-glide.js'
import {glideMixes, waitingFrames, waitingPresence} from '../dist/glide-reveal.js'
import {bandClips, denseMixes, rewrapPresence, shownBands, withTurn} from '../dist/glide-cover.js'
import {viewChangeDuration} from '../dist/graph-canvas/view-change.js'
import {glideKeyframes} from '../dist/constants.js'
import {leaving as ghostLeaving} from '../dist/react/glide-rewrap.js'
import {collapsed, frameKeyframes} from '../dist/frame-margins.js'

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

// A cover clip as a player draws it (`bandClips`'s keyframes, `position` frames through), as stretches of a block
// `height` CSS px tall that are inside it: two keyframes at a frame switch there; between frames, each edge moves on.
function drawnStretches(clips, position, height) {
  const stretches = clip => {
    const ys = [...clip.matchAll(/-?[\d.]+%\s+(-?[\d.]+)%/gu)].map(match => (Number(match[1]) / 100) * height)
    return Array.from({length: ys.length / 4}, (_, index) => [ys[index * 4], ys[index * 4 + 2]])
  }
  const before = clips.findLast(clip => clip.frame <= position)
  const after = clips.find(clip => clip.frame > position) ?? before
  const t = after.frame === before.frame ? 0 : (position - before.frame) / (after.frame - before.frame)
  const [from, to] = [stretches(before.clipPath), stretches(after.clipPath)]
  assert.equal(from.length, to.length, `a player interpolates between clips alike, at frame ${position}`)
  return from.map(([top, bottom], slot) => [top + (to[slot][0] - top) * t, bottom + (to[slot][1] - bottom) * t])
}

// How much of a block `height` CSS px tall a clip draws where `covered` (a stretch down it) is.
const under = (stretches, [top, bottom]) => stretches.reduce((sum, [a, b]) => sum + Math.max(0, Math.min(b, bottom) - Math.max(a, top)), 0)

// Every moment of a glide (`mixes`, its frames), as a player draws it, sampled between each two frames.
const moments = mixes =>
  mixes
    .slice(0, -1)
    .flatMap((mix, index) => [0, 0.25, 0.5, 0.75].map(t => ({position: index + t, mix: mix + (mixes[index + 1] - mix) * t})))

test('what arrives or leaves shows only what a row sliding past it never covers, at every moment, and leaving draws arriving backwards', () => {
  // A row 30 px tall arrives where a row below slides 90 px down past it, from just under its top.
  const block = {box: box(30, 30), offset: {x: 0, y: 0}}
  const mover = {box: box(120, 30), offset: {x: 0, y: -90}}
  const mixes = denseMixes(glideMixes(500), 8)
  const arriving = shownBands(block, [mover], mixes, true)
  const leaving = shownBands(block, [{...mover, box: box(30, 30), offset: {x: 0, y: 90}}], mixes.map(mix => 1 - mix).toReversed(), false)
  assert.ok(arriving && leaving)
  const clips = bandClips(arriving, 30)
  for (const {position, mix} of moments(mixes)) {
    const top = mover.box.y + mover.offset.y * (1 - mix) - block.box.y
    const shared = under(drawnStretches(clips, position, 30), [Math.max(0, top), Math.min(30, top + 30)])
    assert.ok(shared < 1e-6, `drawn under the row at ${mix.toFixed(4)} by ${shared}`)
  }
  assert.ok(under(arriving[0], [0, 30]) < 1e-3, 'hidden while the row is still to pass')
  assert.equal(under(arriving.at(-1), [0, 30]), 30, 'whole as it lands')
  const rounded = frames => frames.map(bands => bands.map(band => band.map(px => Math.round(px * 1e6) / 1e6)))
  assert.deepEqual(rounded(leaving.toReversed()), rounded(arriving), 'leaving draws the frames arriving does, backwards')
  assert.equal(shownBands(block, [{box: box(200, 30), offset: {x: 0, y: 40}}], mixes, true), undefined, 'nothing passes over it')
})

test('what is gone partway (`until`) covers nothing after, so what arrives where it ended is whole as it lands', () => {
  // A row arrives under the foot of a note's old wrap, which stays where it is and is gone 0.4 of the way through.
  const block = {box: box(60, 30), offset: {x: 0, y: 0}}
  const wrap = {box: box(0, 80), offset: {x: 0, y: 0}}
  const mixes = denseMixes(glideMixes(500), 8)
  const shown = shownBands(block, [{...wrap, until: 0.4}], mixes, true)
  assert.ok(shown)
  const at = index => under(shown[index], [0, 30])
  assert.ok(at(0) < 30, 'hidden under the old wrap while it is drawn')
  const gone = mixes.findIndex(mix => mix > 0.4)
  for (let index = gone + 1; index < mixes.length; index += 1) assert.equal(at(index), 30, `whole at ${mixes[index].toFixed(4)}`)
  assert.ok(under(shownBands(block, [wrap], mixes, true).at(-1), [0, 30]) < 30, 'drawn to the end, it would hide it as it lands')
})

test('what arrives or leaves stays hidden while rows slide across or meet over it, between every two frames, both ways', () => {
  const block = {box: box(0, 30), offset: {x: 0, y: 0}}
  const mixes = denseMixes(glideMixes(500), 8)
  const across = (from, to) => ({box: {x: to, y: 0, width: 300, height: 30}, offset: {x: from - to, y: 0}})
  const cases = [
    // A row as wide as it slides across it on its line, from wholly before it to wholly past it, each way.
    {name: 'rightward', movers: [across(-300, 600)]},
    {name: 'leftward', movers: [across(600, -300)]},
    // Two rows slide up past it, the second behind the first, their sweeps meeting over it.
    {
      name: 'meeting',
      movers: [
        {box: box(-200, 40), offset: {x: 0, y: 260}},
        {box: box(-120, 30), offset: {x: 0, y: 200}},
      ],
    },
  ]
  for (const {name, movers} of cases) {
    for (const arrives of [true, false]) {
      const shown = shownBands(block, movers, mixes, arrives)
      assert.ok(shown)
      const clips = bandClips(shown, 30)
      for (const {position, mix} of moments(mixes)) {
        const drawn = drawnStretches(clips, position, 30)
        for (const mover of movers) {
          const [x, y] = [mover.box.x + mover.offset.x * (1 - mix), mover.box.y + mover.offset.y * (1 - mix)]
          if (Math.min(300, x + mover.box.width) - Math.max(0, x) <= 1) continue
          const shared = under(drawn, [Math.max(0, y), Math.min(30, y + mover.box.height)])
          assert.ok(shared < 1e-6, `${name}, ${arrives ? 'arriving' : 'leaving'}: ${shared} px drawn under a row at ${mix.toFixed(4)}`)
        }
      }
    }
  }
})

test("a rewrapped block's two wraps are never drawn between the same two frames, and dissolve into each other at the turn", () => {
  const last = glideKeyframes
  const keyframes = old =>
    withTurn(
      glideMixes(500).map((mix, index) => ({offset: index / last, mix})),
      (offset, mix) => ({offset, mix}),
    ).map(({offset, mix}) => ({offset, opacity: rewrapPresence(mix, old)}))
  const [before, after] = [keyframes(true), keyframes(false)]
  // As a player draws them: each keyframe's opacity, eased straight to the next.
  const played = (frames, offset) => {
    const next = frames.findIndex(frame => frame.offset >= offset)
    const [a, b] = [frames[Math.max(0, next - 1)], frames[next]]
    if (!b || !a || b.offset === a.offset) return (b ?? a).opacity
    return a.opacity + ((b.opacity - a.opacity) * (offset - a.offset)) / (b.offset - a.offset)
  }
  let dark = 0
  for (let step = 0; step <= 2000; step += 1) {
    const offset = step / 2000
    const [old, now] = [played(before, offset), played(after, offset)]
    assert.ok(old === 0 || now === 0, `both wraps drawn at ${offset}: ${old}, ${now}`)
    if (Math.max(old, now) < 0.1) dark += 1
  }
  assert.equal(played(before, 0), 1, 'the old wrap is whole as the change starts')
  assert.equal(played(after, 1), 1, 'the new wrap is whole as it lands')
  assert.ok(dark / 2000 < 0.05, `neither is drawn for ${((dark / 2000) * 100).toFixed(1)}% of the change`)
})

test("a rewrapped block's old wrap is covered on the glide's own frames, evenly spaced, not on the extra one its fade has", () => {
  const block = {}
  const [was, now] = [box(40), box(80)]
  const {departure, mixes} = ghostLeaving(block, was, new Map([[block, now]]), new Map(), 500)
  assert.equal(departure.length, glideKeyframes + 2, 'its fade has one frame more, at the turn')
  assert.deepEqual(
    mixes,
    departureFrames(was, now, 500).map(frame => frame.mix),
    'what covers it runs on the frames every block moves on',
  )
})

test('a frame drawn at an eased height keeps what follows it where it goes at every moment, its margin collapsed as the page collapses it', () => {
  // As a player draws the keyframes: each value eased straight from one keyframe to the next.
  const played = (frames, offset, key) => {
    const next = frames.findIndex(frame => frame.offset > offset)
    if (next < 0) return frames.at(-1)[key]
    const [a, b] = [frames[next - 1] ?? frames[0], frames[next]]
    if (b.offset === a.offset) return b[key]
    return a[key] + ((b[key] - a[key]) * (offset - a.offset)) / (b.offset - a.offset)
  }
  const heights = (from, to) => glideMixes(500).map(mix => to + (from - to) * (1 - mix))
  for (const [from, to] of [
    [220, 100],
    [100, 220],
  ]) {
    for (const next of [20, -6, undefined]) {
      const own = 12
      const frames = frameKeyframes(heights(from, to), to, own, next)
      // Where the next block starts, from this one's top: its height, and the room its margin leaves.
      const room = (height, margin) => height + (next === undefined ? margin : collapsed(margin, next))
      const settled = room(to, own)
      for (let step = 0; step <= 4000; step += 1) {
        const offset = step / 4000
        const at = room(played(frames, offset, 'height'), played(frames, offset, 'margin'))
        assert.ok(Math.abs(at - settled) < 1e-6, `${from} to ${to}, next ${next}: what follows moves ${at - settled} px at ${offset}`)
      }
    }
  }
})
