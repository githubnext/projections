import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  farthestTravel,
  followRoute,
  morphFrames,
  openingPresence,
  viewChangeDuration,
  viewChangeMix,
} from '../dist/graph-canvas/view-change.js'
import {viewChangeLongestMs, viewChangeShortestMs} from '../dist/constants.js'
import {clampZoom, heldZoom, stepZoom} from '../dist/zoom.js'
import {drawnMidMove, foldsOf} from '../dist/react/graph-canvas/moving-view.js'
import {keptCard, keptThrough} from '../dist/react/graph-canvas/kept-cards.js'

// A change of view (a group opened, the Changes scope and All): every frame between the two views, on one clock.

const card = (id, x, y, extra = {}) => ({id, x, y, width: 200, height: 60, opacity: 1, group: false, status: 'unchanged', ...extra})
const frame = (nodes, edges = []) => ({nodes, edges, junctions: [], blocks: [], width: 1000, height: 1000})
/** A route from `from`'s right face to `to`'s left face, as a straight cubic. */
const route = (from, to) => {
  const start = {x: from.x + from.width / 2, y: from.y},
    end = {x: to.x - to.width / 2, y: to.y}
  const third = share => ({x: start.x + (end.x - start.x) * share, y: start.y + (end.y - start.y) * share})
  return [start, third(1 / 3), third(2 / 3), end]
}
const edge = (from, to) => ({
  key: `${from.id}-${to.id}`,
  id: `${from.id}-${to.id}`,
  fromId: from.id,
  toId: to.id,
  opacity: 1,
  status: 'unchanged',
  points: route(from, to),
  shared: false,
  containment: false,
  local: 0,
})

// The Changes scope: a changed card and the fold standing for its two unchanged dependencies, far away from where All
// draws them. All: the card and the two dependencies, without the fold.
const changed = card('changed', 100, 100, {status: 'modified'})
const fold = card('fold', 400, 100, {height: 28})
const one = card('one', 400, -900)
const two = card('two', 400, -800)
const changes = frame([changed, fold], [edge(changed, fold)])
const all = frame([changed, one, two], [edge(changed, one), edge(changed, two)])
const folds = new Map([
  ['one', 'fold'],
  ['two', 'fold'],
])
const mixes = Array.from({length: 101}, (_, index) => index / 100)
const byId = drawn => new Map(drawn.nodes.map(node => [node.id, node]))

test('the cards a fold stands for open out of its card and fold back into it on the same frames, backwards', () => {
  // As it first shows, a member has come an eighth of the way out of the fold's card towards where All puts it, rather
  // than appearing there, 900 units away.
  const early = 0.12
  const first = byId(morphFrames(changes, all, early, folds))
  for (const member of [one, two]) {
    const drawn = first.get(member.id)
    const expected = {x: fold.x + (member.x - fold.x) * early, y: fold.y + (member.y - fold.y) * early}
    assert.ok(Math.hypot(drawn.x - expected.x, drawn.y - expected.y) < 1e-6, `${member.id} at ${drawn.x}, ${drawn.y}`)
    assert.ok(drawn.opacity < 0.05, `${member.id} starts faint: ${drawn.opacity}`)
  }
  for (const mix of mixes.slice(1, -1)) {
    const opening = byId(morphFrames(changes, all, mix, folds))
    const closing = byId(morphFrames(all, changes, 1 - mix, folds))
    for (const id of ['one', 'two', 'changed']) {
      const a = opening.get(id),
        b = closing.get(id)
      assert.equal(a === undefined, b === undefined, `${id} at ${mix}`)
      if (!a) continue
      for (const key of ['x', 'y', 'width', 'height', 'opacity']) assert.ok(Math.abs(a[key] - b[key]) < 1e-9, `${id}.${key} at ${mix}`)
    }
  }
  assert.equal(openingPresence(0), 0)
  assert.equal(openingPresence(1), 1)
})

test('laid out again before a fold has opened, the move that replaces it still opens the fold’s cards out of it', () => {
  // Early in Changes→All, the frame drawn shows the fold but none of its cards yet; All is then laid out again.
  const early = 0.05
  const drawn = morphFrames(changes, all, early, folds)
  assert.ok(!byId(drawn).has('one'), 'the fold has not opened')
  const relaid = frame([changed, card('one', 420, -900), card('two', 420, -800)])
  const last = {transition: undefined, target: all, bounds: {minX: 0, minY: 0}, scale: 1, folds: new Map()}
  const moving = byId(morphFrames(drawn, relaid, 0.12, drawnMidMove(last, folds).folds))
  for (const id of ['one', 'two']) {
    const member = moving.get(id)
    assert.ok(member && Math.abs(member.y - fold.y) < 200, `${id} opens out of the fold, at ${member?.y}`)
  }
})

test('laid out again while an activation still draws the card activated, the move keeps that card in its place', () => {
  // A boundary opened into its module: the move still draws the boundary's card, not yet the module standing for it.
  const drawn = frame([changed, card('boundary:extractors', 400, 100)])
  const change = {to: 'extractors', at: {x: 0, y: 0}}
  assert.deepEqual(keptThrough(drawn, change, {from: 'boundary:extractors', to: 'extractors'}), {
    from: 'boundary:extractors',
    to: 'extractors',
  })
  // Once the module is drawn, it keeps itself.
  const later = frame([changed, card('extractors', 400, 100)])
  assert.deepEqual(keptThrough(later, change, {from: 'boundary:extractors', to: 'extractors'}), {from: 'extractors', to: 'extractors'})
  // A scope's kept card keeps itself; none kept, nothing is.
  assert.deepEqual(keptThrough(later, {to: 'changed', at: {x: 0, y: 0}}, undefined), {from: 'changed', to: 'changed'})
  assert.equal(keptThrough(later, undefined, undefined), undefined)
})

test('no card moves, resizes or fades in a step more than its whole change spread over the step', () => {
  for (const [from, to] of [
    [changes, all],
    [all, changes],
  ]) {
    let previous
    for (const mix of mixes) {
      const drawn = byId(morphFrames(from, to, mix, folds))
      if (previous) {
        for (const [id, node] of drawn) {
          const was = previous.get(id)
          if (!was) {
            assert.ok(node.opacity < 0.1, `${id} appears at ${mix} already ${node.opacity} opaque`)
            continue
          }
          // A move from a fold's card to a member's place is at most 1,000 units; a hundredth of that per step,
          // with room for the move's last step landing on the end layout.
          assert.ok(Math.hypot(node.x - was.x, node.y - was.y) <= 12, `${id} jumps at ${mix}`)
          assert.ok(Math.abs(node.opacity - was.opacity) <= 0.05, `${id} pops at ${mix}: ${was.opacity} to ${node.opacity}`)
        }
        for (const [id, was] of previous) {
          if (!drawn.has(id)) assert.ok(was.opacity < 0.1, `${id} vanishes at ${mix} from ${was.opacity}`)
        }
      }
      previous = drawn
    }
  }
})

test('drawn frame by frame, a card slows to a stop where it lands rather than arriving at full speed', () => {
  // A card both views draw, 1,000 units apart, drawn at 60 frames a second up to the change's end.
  const from = frame([card('moved', 0, 0)]),
    to = frame([card('moved', 0, 1000)])
  const duration = viewChangeDuration(farthestTravel(from, to, new Map(), 1))
  const frameMs = 1000 / 60
  const frames = Math.ceil(duration / frameMs)
  const at = index => morphFrames(from, to, viewChangeMix(Math.min(duration, index * frameMs), duration)).nodes[0]
  // How far the card moves in each frame.
  const steps = Array.from({length: frames}, (_, index) => {
    const was = at(index),
      now = at(index + 1)
    return Math.hypot(now.x - was.x, now.y - was.y)
  })
  const fastest = Math.max(...steps)
  // Over about the last tenth of a second, every frame moves it less than the one before it.
  const landing = steps.slice(-6)
  for (const [index, step] of landing.entries()) {
    if (index) assert.ok(step < landing[index - 1], `frame ${frames - landing.length + index} moves ${step}, after ${landing[index - 1]}`)
  }
  // Its last frame barely moves it: no jump onto the new layout.
  assert.ok(steps.at(-1) < fastest / 20, `the last frame moves ${steps.at(-1)} units, the fastest ${fastest}`)
  assert.ok(steps.at(-1) < 1, `the last frame moves ${steps.at(-1)} units`)
  assert.equal(viewChangeMix(duration, duration), 1)
  assert.ok(viewChangeMix(0, duration) > 0, 'the first frame is under way')
})

test('a view change takes longer the farther its farthest card travels, from a brisk hop to a capped rearrangement', () => {
  // A short hop takes the shortest; a whole large graph rearranging (thousands of px) close to the longest, never more.
  assert.equal(viewChangeDuration(0), viewChangeShortestMs)
  assert.equal(viewChangeDuration(100), viewChangeShortestMs)
  const whole = viewChangeDuration(3765)
  assert.ok(whole > 0.85 * viewChangeLongestMs && whole <= viewChangeLongestMs, `a 3,765 px move takes ${whole} ms`)
  assert.equal(viewChangeDuration(1e6), viewChangeLongestMs)
  // Never shorter for a farther move, and each extra pixel adds less than the one before it.
  const distances = Array.from({length: 200}, (_, index) => index * 25)
  for (const [index, travel] of distances.entries()) {
    if (index) assert.ok(viewChangeDuration(travel) >= viewChangeDuration(distances[index - 1]), `shorter at ${travel} px`)
  }
  assert.ok(viewChangeDuration(1000) - viewChangeDuration(500) > viewChangeDuration(2500) - viewChangeDuration(2000))
})

test('the farthest travel counts cards opening out of a fold and folding into it, at the scale drawn, both ways', () => {
  // Opening the fold, `one` moves 1,000 units out of the fold's card; folding it, 1,000 units back into it.
  assert.equal(farthestTravel(changes, all, folds, 1), 1000)
  assert.equal(farthestTravel(all, changes, folds, 1), 1000)
  assert.equal(farthestTravel(changes, all, folds, 0.5), 500)
  // A card only one view draws, with no fold, fades where it is: it travels nowhere.
  assert.equal(farthestTravel(frame([changed]), frame([changed, card('new', 900, 900)]), new Map(), 1), 0)
})

test('a relationship only one view draws stays on its cards while they move, and fades with the card it brings', () => {
  for (const [from, to] of [
    [changes, all],
    [all, changes],
  ]) {
    for (const mix of mixes.slice(1, -1)) {
      const drawn = morphFrames(from, to, mix, folds)
      const nodes = byId(drawn)
      for (const link of drawn.edges) {
        const source = nodes.get(link.fromId),
          target = nodes.get(link.toId)
        const start = link.points[0],
          end = link.points.at(-1)
        assert.ok(Math.abs(start.x - (source.x + source.width / 2)) < 1e-6, `${link.key} leaves its source's face at ${mix}`)
        assert.ok(Math.abs(start.y - source.y) < 1e-6, `${link.key} leaves its source at ${mix}`)
        assert.ok(Math.abs(end.x - (target.x - target.width / 2)) < 1e-6, `${link.key} reaches its target's face at ${mix}`)
        assert.ok(Math.abs(end.y - target.y) < 1e-6, `${link.key} reaches its target at ${mix}`)
        assert.ok(link.opacity <= Math.min(source.opacity, target.opacity) + 1e-9, `${link.key} outlasts its cards at ${mix}`)
      }
    }
  }
})

test('a card only one view draws passes under the cards both draw', () => {
  for (const [from, to] of [
    [changes, all],
    [all, changes],
  ]) {
    const order = morphFrames(from, to, 0.5, folds).nodes.map(node => node.id)
    assert.equal(order.at(-1), 'changed', order.join(', '))
  }
})

test('a new scope keeps in place the first card in view both scopes draw, and boundaries are never it', () => {
  const boundary = card('boundary', 0, 0, {group: true})
  const before = frame([boundary, card('gone', 0, 0), changed, fold])
  const after = frame([boundary, changed, one])
  assert.equal(keptCard(['boundary', 'gone', 'changed', 'fold'], before, after), 'changed')
  assert.equal(keptCard(['gone', 'fold'], before, after), undefined)
  // Before the view is read, where a view opens: the first changed card both draw.
  assert.equal(keptCard([], before, after), 'changed')
})

test('a route carried with its cards keeps its source stub where the source is, however far its target moves', () => {
  // Three segments: a stub out of the source, a run across and a lead-in to the target.
  const course = [
    {x: 100, y: 0},
    {x: 104, y: 0},
    {x: 108, y: 0},
    {x: 112, y: 0},
    {x: 150, y: 0},
    {x: 250, y: 100},
    {x: 288, y: 100},
    {x: 292, y: 100},
    {x: 296, y: 100},
    {x: 300, y: 100},
  ]
  const source = {x: 0, y: 0, width: 200, height: 60}
  const was = {from: source, to: {x: 400, y: 100, width: 200, height: 60}}
  const now = {from: source, to: {x: 400, y: 700, width: 200, height: 60}}
  const carried = followRoute(course, was, now)
  assert.deepEqual(carried.slice(0, 2), course.slice(0, 2))
  assert.deepEqual(carried.at(-1), {x: 300, y: 700})
})

test('a scale held across a change of content stays below the new fit only when held below it', () => {
  assert.equal(heldZoom(0.67, 1), 1)
  assert.equal(heldZoom(0.67, 1, true), 0.67)
  assert.equal(heldZoom(1.5, 1, true), 1.5)
  // Held below the fit, zooming out keeps the zoom rather than enlarging the drawing to the fit; zooming in enlarges it.
  assert.equal(stepZoom(0.67, 1 / 1.5, 1), 0.67)
  assert.ok(stepZoom(0.67, 1.5, 1) > 0.67)
  assert.equal(stepZoom(2, 1 / 2, 1), 1)
  // Zooming in below the fit steps by its factor, rather than jumping to the fit; a step of 1 changes nothing.
  assert.ok(Math.abs(stepZoom(0.2, Math.exp(1 / 400), 1) - 0.2 * Math.exp(1 / 400)) < 1e-9)
  assert.equal(stepZoom(0.2, 1, 1), 0.2)
  assert.equal(stepZoom(0.9, 1.5, 1), clampZoom(1.35, 1))
})

test('a relationship into a block opening out of a fold stays on the block’s tray, not its card', () => {
  // All draws the fold's members in a block, its tray at its own place: the relationship to `one` ends on the tray.
  const block = {key: 'block', x: 400, y: -850, width: 240, height: 200, opacity: 1, members: ['one', 'two']}
  const tray = {...card('tray', block.x, block.y), width: block.width, height: block.height}
  const blocked = {...all, edges: [edge(changed, tray)].map(link => ({...link, toId: 'one', key: 'into-block'})), blocks: [block]}
  let drawn = 0
  // Opening the fold and closing it: on the tray's face, only while the tray is drawn and never more present than it.
  for (const [from, to] of [
    [changes, blocked],
    [blocked, changes],
  ]) {
    for (const mix of mixes.slice(1, -1)) {
      const morphed = morphFrames(from, to, mix, folds)
      const link = morphed.edges.find(each => each.key === 'into-block')
      if (!link) continue
      drawn += 1
      const shown = morphed.blocks.find(each => each.key === 'block')
      assert.ok(shown && link.opacity <= shown.opacity + 1e-9, `drawn with its tray at ${mix}`)
      assert.ok(Math.abs(link.points.at(-1).x - (block.x - block.width / 2)) < 1e-6, `on the tray's face at ${mix}`)
      assert.ok(Math.abs(link.points.at(-1).y - block.y) < 1e-6, `at the tray's middle at ${mix}`)
    }
  }
  assert.ok(drawn > 20, `drawn at ${drawn} mixes`)
})

test('the cards folds stand for: neighbour groups’ members and what a drawn card presents', () => {
  const groups = new Map([['fold', {members: ['one', 'two']}]])
  const aliases = id => (id === 'changed' ? ['framework'] : undefined)
  assert.deepEqual(
    [...foldsOf(changes, groups, aliases)],
    [
      ['one', 'fold'],
      ['two', 'fold'],
      ['framework', 'changed'],
    ],
  )
})
