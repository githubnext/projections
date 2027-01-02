import {test} from 'node:test'
import assert from 'node:assert/strict'
import {glideGapInset, glideGaps} from '../dist/glide-gaps.js'
import {departureFrames, glideFrames, planGlide} from '../dist/scope-glide.js'
import {glideKeyframes} from '../dist/constants.js'

// A list's rows across a view change: rows both views draw (`kept`), and what only one draws, placed in the gap its
// neighbors leave it.

const row = (y, height = 40) => ({x: 0, y, width: 300, height})
const kept = (key, was, now, height = 40) => ({key, was: row(was, height), now: row(now, height)})
const middle = box => box.y + box.height / 2

test('a row arriving between two that touched starts halfway between them, where they touched, and travels with them', () => {
  const above = kept('above', 0, 0)
  const below = kept('below', 40, 80)
  const placed = glideGaps([above, below], [above, {key: 'new', now: row(40)}, below])
  const place = placed.get('new')
  assert.equal(place.axis, 'y')
  assert.equal(place.arrives, true)
  assert.equal(place.size, 40)
  // Halfway between its neighbors' middles in the old view (20 and 60): the seam at 40.
  assert.equal(middle(row(40)) + place.offset.y, (middle(above.was) + middle(below.was)) / 2)
  assert.equal(place.offset.x, 0)
  assert.deepEqual(glideGapInset(place, 0), {start: 20, end: 20}, 'nothing of it shows at first')
  assert.deepEqual(glideGapInset(place, 1), {start: 0, end: 0}, 'all of it shows once it lands')
})

test('a row leaving is a row arriving played backwards', () => {
  const above = kept('above', 0, 0)
  const below = kept('below', 40, 80)
  const arriving = glideGaps([above, below], [above, {key: 'row', now: row(40)}, below]).get('row')
  const flip = ({key, was, now}) => ({key, was: now, now: was})
  const leaving = glideGaps([flip(above), {key: 'row', was: row(40)}, flip(below)], [flip(above), flip(below)]).get('row')
  assert.equal(leaving.arrives, false)
  assert.deepEqual(leaving.offset, arriving.offset)
  for (let mix = 0; mix <= 1; mix += 0.05) assert.deepEqual(glideGapInset(leaving, mix), glideGapInset(arriving, 1 - mix))
})

/**
 * What each row of a list shows at `mix` through a glide, on screen, as a player interpolates its keyframes: its span
 * along the list's axis, clipped to its window. Rows both views draw move by their steps; gap rows by theirs.
 */
function drawnSpans(items, leaving, mix) {
  const {steps, duration} = planGlide(items)
  const at = frames => {
    const position = mix * glideKeyframes
    const index = Math.min(glideKeyframes - 1, Math.floor(position))
    const [a, b] = [frames[index], frames[index + 1]]
    const t = position - index
    const [from, to] = [a.inset ?? {start: 0, end: 0}, b.inset ?? {start: 0, end: 0}]
    return {y: a.y + (b.y - a.y) * t, start: from.start + (to.start - from.start) * t, end: from.end + (to.end - from.end) * t}
  }
  const spans = new Map()
  for (const item of items) {
    const step = steps.find(({key}) => key === item.key)
    const frame = step ? at(glideFrames(step, duration)) : {y: 0, start: 0, end: 0}
    spans.set(item.key, [item.now.y + frame.y + Math.max(0, frame.start), item.now.y + item.now.height + frame.y - Math.max(0, frame.end)])
  }
  for (const {key, was, gap} of leaving) {
    const frame = at(departureFrames(was, undefined, duration, gap))
    spans.set(key, [was.y + frame.y + Math.max(0, frame.start), was.y + was.height + frame.y - Math.max(0, frame.end)])
  }
  return spans
}

test('what leaves and what arrives in one gap (a fold opening into its rows) share the room, never over each other or a neighbor', () => {
  // Old: above, a fold, below. New: above, four rows the fold held, below.
  const above = kept('above', 0, 0)
  const below = kept('below', 70, 200)
  const fold = {key: 'fold', was: row(40, 30)}
  const opened = ['a', 'b', 'c', 'd'].map((key, index) => ({key, now: row(40 + index * 40)}))
  const placed = glideGaps([above, fold, below], [above, ...opened, below])
  assert.equal(placed.size, 5)
  // The rows the fold held move as one run, never over each other: each at the same offset.
  assert.equal(new Set(opened.map(({key}) => placed.get(key).offset.y)).size, 1)
  const items = [above, ...opened, below].map(block => ({...block, gap: block.was ? undefined : placed.get(block.key)}))
  const leaving = [{...fold, gap: placed.get('fold')}]
  for (const direction of ['forward', 'backward']) {
    for (let step = 0; step <= 400; step += 1) {
      const mix = direction === 'forward' ? step / 400 : 1 - step / 400
      const spans = [...drawnSpans(items, leaving, mix).entries()]
        .filter(([, [start, end]]) => end - start > 1e-3)
        .toSorted(([, a], [, b]) => a[0] - b[0])
      for (let index = 1; index < spans.length; index += 1) {
        const [[before, [, end]], [after, [start]]] = [spans[index - 1], spans[index]]
        // The first frame of an arrival is already under way (`firstFrameMix`), a millionth of the change.
        assert.ok(start >= end - 1e-3, `${after} is drawn over ${before} at ${mix.toFixed(4)} (${start} < ${end})`)
      }
    }
  }
})

test('a run with a neighbor on one side only travels with it; with none, it starts where the list does', () => {
  // The run's middle starts at its neighbor's old end, moving as that neighbor does.
  const above = kept('above', 0, 100)
  const trailing = glideGaps([above], [above, {key: 'one', now: row(140)}, {key: 'two', now: row(180)}])
  assert.equal(trailing.get('one').offset.y, trailing.get('two').offset.y)
  assert.equal(180 + trailing.get('one').offset.y, 40, 'the run of two, 140 to 220, starts with its middle at 40')
  const below = kept('below', 0, 80)
  const leading = glideGaps([below], [{key: 'first', now: row(0)}, {key: 'second', now: row(40)}, below])
  assert.equal(40 + leading.get('first').offset.y, 0, 'the run of two, 0 to 80, starts with its middle at 0')
  const alone = glideGaps([], [{key: 'only', now: row(20)}], {key: 'list', was: row(300, 0), now: row(10, 100)})
  // Its run spans from the list's start (10) to its end (60): its middle starts where the list started in the old view.
  assert.equal(35 + alone.get('only').offset.y, 300)
})

test('a list that wraps, or whose rows change order, keeps what arrives where it goes', () => {
  const card = (x, y) => ({x, y, width: 100, height: 100})
  const grid = glideGaps(
    [
      {key: 'a', was: card(0, 0), now: card(0, 0)},
      {key: 'b', was: card(100, 0), now: card(0, 100)},
    ],
    [
      {key: 'a', was: card(0, 0), now: card(0, 0)},
      {key: 'new', now: card(100, 0)},
      {key: 'b', was: card(100, 0), now: card(0, 100)},
    ],
  )
  assert.equal(grid.size, 0)
  const first = kept('first', 0, 80)
  const second = kept('second', 40, 0)
  assert.equal(glideGaps([first, second], [second, {key: 'new', now: row(40)}, first]).size, 0)
})

test('a row arriving in a gap is drawn whole through a widening window rather than faded in; one leaving shrinks out', () => {
  const above = kept('above', 0, 0)
  const below = kept('below', 40, 80)
  const gap = glideGaps([above, below], [above, {key: 'new', now: row(40)}, below]).get('new')
  const {steps} = planGlide([above, {key: 'new', now: row(40), gap}, below])
  const step = steps.find(({key}) => key === 'new')
  assert.equal(step.opens, false)
  assert.deepEqual(step.gap, gap)
  const frames = glideFrames(step, 500, 0.9)
  assert.ok(
    frames.every(({opacity}) => opacity === 0.9),
    'as present as it is drawn, from the start',
  )
  // Its first frame is already under way (`firstFrameMix`): a sliver of a thousandth of a pixel at most.
  assert.ok(Math.abs(frames[0].inset.start - 20) < 1e-3 && Math.abs(frames[0].inset.end - 20) < 1e-3)
  assert.deepEqual(frames.at(-1).inset, {start: 0, end: 0})
  assert.ok(Math.abs(frames[0].y - gap.offset.y) < 1e-3)
  const leaving = departureFrames(row(40), row(0, 0), 500, {...gap, arrives: false})
  assert.ok(
    leaving.every(({opacity}) => opacity === 1),
    'drawn whole, not faded, nor taken into a fold',
  )
  assert.deepEqual(leaving[0].inset, {start: 0, end: 0})
  assert.deepEqual(leaving.at(-1).inset, {start: 20, end: 20})
  assert.equal(leaving.at(-1).y, gap.offset.y)
})

test('a row caught halfway into its gap by a reversed switch leaves from what showed of it, not whole again', () => {
  // Mid-glide, the gap between its neighbors is 20 px (40 to 60); the row's box, 30 to 70, shows only in it.
  const above = kept('above', 0, 0)
  const below = {key: 'below', was: row(60), now: row(40)}
  const caught = {key: 'caught', was: row(30), shown: row(40, 20)}
  const place = glideGaps([above, caught, below], [above, below]).get('caught')
  assert.equal(place.arrives, false)
  const shows = mix => {
    const {start, end} = glideGapInset(place, mix)
    return [30 + place.offset.y * mix + Math.max(0, start), 70 + place.offset.y * mix - Math.max(0, end)]
  }
  assert.deepEqual(shows(0), [40, 60], 'exactly what showed as the switch turned')
  const [top, bottom] = shows(1)
  assert.ok(bottom - top <= 1e-9, 'nothing once its neighbors close the gap')
  for (let mix = 0; mix <= 1; mix += 0.01) {
    const [start, end] = shows(mix)
    if (end - start <= 1e-9) continue
    assert.ok(start >= 40 - 1e-9, 'never over the row above')
    assert.ok(end <= 60 - 20 * mix + 1e-9, 'never over the row below as it closes in')
  }
})

test('a row arriving in a list with no neighbors and no box of its own starts where the list starts, not at the top of the screen', () => {
  // The glide's root is the list: nothing gives its old box, and nothing was in it.
  const place = glideGaps([], [{key: 'only', now: row(300)}]).get('only')
  assert.equal(middle(row(300)) + place.offset.y, 300, 'its middle starts at the list’s start, 300, rather than 0')
})
