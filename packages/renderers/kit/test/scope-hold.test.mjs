import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {nextScopeHold, scopeHoldMachine, unheld} from '../dist/scope-hold.js'
import {cameraHoldMachine, freeCamera} from '../dist/camera-hold.js'
import {cameraLeastMovePx} from '../dist/constants/scope-camera.js'

// The scale held across a switch between Changes and All: until the view has moved, or the switch is taken back.

const at = (held, view, switched = false, scope = 'all') =>
  nextScopeHold(held, {switched, scope, drawnScale: 0.5, lastLaid: 'changes'}, view)
const resting = {switching: false, moving: false}

test('a switch holds the scale until the view has moved to the new scope', () => {
  const held = at(unheld, {switching: true, moving: false, laidScope: 'changes'}, true)
  assert.deepEqual(held, {kind: 'held', scope: 'all', scale: 0.5, from: 'changes'})
  // Laid out, landed: the new layout is drawn, its move starts in the next render; held on.
  assert.equal(at(held, {...resting, laidScope: 'all'}), held)
  const moving = at(held, {switching: false, moving: true, laidScope: 'all'})
  assert.equal(moving.kind, 'moving')
  assert.equal(at(moving, {...resting, laidScope: 'all'}), unheld, 'let go once it has moved')
})

test('a switch taken back before its layout lands lets the scale go, as nothing moves', () => {
  // Changes to All, and back to Changes while All is laid out: the second switch began with Changes still drawn.
  const back = nextScopeHold(
    unheld,
    {switched: true, scope: 'changes', drawnScale: 0.5, lastLaid: 'changes'},
    {switching: true, moving: false, laidScope: 'changes'},
  )
  assert.equal(back.kind, 'held')
  assert.equal(at(back, {switching: true, moving: false, laidScope: 'changes'}), back, 'held while laying out')
  assert.equal(at(back, {...resting, laidScope: 'changes'}), unheld, 'let go once nothing is laid out')
})

test('under reduced motion, where nothing moves, the scale is held until the next switch', () => {
  const held = at(unheld, {switching: true, moving: false, laidScope: 'changes'}, true)
  assert.equal(at(held, {...resting, laidScope: 'all'}), held)
  // A picture not laid out in the background (no laidScope) holds the same way.
  assert.equal(at(held, resting), held)
})

test("switched back mid-move, the last switch's move ending doesn't let go the scale held for the new one", () => {
  // Changes to All is moving (All's layout drawn) when the person switches back to Changes, which is laid out.
  const back = nextScopeHold(
    unheld,
    {switched: true, scope: 'changes', drawnScale: 0.5, lastLaid: 'all'},
    {switching: true, moving: true, laidScope: 'all'},
  )
  assert.equal(back.kind, 'held')
  const stillAll = nextScopeHold(
    back,
    {switched: false, scope: 'changes', drawnScale: 0.5, lastLaid: 'all'},
    {
      switching: true,
      moving: true,
      laidScope: 'all',
    },
  )
  assert.equal(stillAll.kind, 'held', "All's move isn't this switch's")
  // Changes lands; its move starts in the next render: held on, then let go once it has moved.
  const landed = nextScopeHold(
    stillAll,
    {switched: false, scope: 'changes', drawnScale: 0.5, lastLaid: 'all'},
    {
      switching: false,
      moving: false,
      laidScope: 'changes',
    },
  )
  assert.equal(landed, stillAll, 'held until its own move')
  const moving = nextScopeHold(
    landed,
    {switched: false, scope: 'changes', drawnScale: 0.5, lastLaid: 'changes'},
    {
      switching: false,
      moving: true,
      laidScope: 'changes',
    },
  )
  assert.equal(moving.kind, 'moving')
})

const scopes = ['changes', 'all']
const views = scopes.flatMap(laidScope =>
  [false, true].flatMap(switching => [false, true].map(moving => ({type: 'viewed', switching, moving, laidScope}))),
)

test('a scale is held from a switch until its own move has run, or until the switch is taken back', () => {
  explore(scopeHoldMachine, {
    from: unheld,
    events: [
      ...scopes.flatMap(scope => scopes.map(lastLaid => ({type: 'switched', scope, scale: 0.5, lastLaid}))),
      {type: 'switched', scope: 'all', scale: 0, lastLaid: 'changes'},
      ...views,
      {type: 'viewed', switching: false, moving: false},
    ],
    invariants: {
      'a held scale is one drawn': state => state.kind === 'unheld' || state.scale > 0,
    },
    transitions: {
      'a switch holds the scale drawn as it began, if one was': ({from, event, to}) =>
        event.type !== 'switched' ||
        (event.scale > 0 ? to.kind === 'held' && to.scope === event.scope && to.scale === event.scale : to === from),
      "only the switch's own move marks it moving": ({from, event, to}) =>
        event.type !== 'viewed' ||
        from.kind !== 'held' ||
        to.kind !== 'moving' ||
        (event.moving && (event.laidScope === undefined || event.laidScope === from.scope)),
      'a hold lets go only once nothing is laid out or moving': ({from, event, to}) =>
        from.kind === 'unheld' || to.kind !== 'unheld' || (event.type === 'viewed' && !event.switching && !event.moving),
      'a hold not yet moving lets go only if its switch was taken back': ({from, event, to}) =>
        event.type !== 'viewed' || from.kind !== 'held' || to.kind !== 'unheld' || event.laidScope === from.from,
    },
  })
})

test('a landed view is held in place until the cards have moved, or the move never starts, and only scrolled back', () => {
  const near = cameraLeastMovePx / 2
  const far = cameraLeastMovePx * 10
  explore(cameraHoldMachine, {
    from: freeCamera,
    events: [
      {type: 'landed', landing: 1, x: 0, y: 0},
      ...[0, near, far].flatMap(x => [false, true].map(morphing => ({type: 'drawn', at: {x, y: 0}, morphing}))),
    ],
    invariants: {
      'a held view is placed somewhere': state => state.kind === 'free' || (Number.isFinite(state.x) && Number.isFinite(state.y)),
    },
    transitions: {
      'a view is let go, and noted, once the cards have moved or the move never started': ({from, event, to, effects}) =>
        to.kind !== 'free' ||
        from.kind === 'free' ||
        (effects.some(effect => effect.type === 'release') &&
          ((from.kind === 'moving' && event.type === 'drawn' && !event.morphing) || (from.kind === 'waiting' && event.type === 'timeout'))),
      'a drawing moved in the stage is scrolled back by as much': ({from, event, to, effects}) =>
        event.type !== 'drawn' ||
        from.kind === 'free' ||
        to.kind === 'free' ||
        effects.every(effect => effect.type === 'scroll' && effect.x === event.at.x - from.x && effect.y === event.at.y - from.y),
      'a drawing moved less than rounding is left where it is': ({from, event, effects}) =>
        event.type !== 'drawn' ||
        from.kind === 'free' ||
        Math.max(Math.abs(event.at.x - from.x), Math.abs(event.at.y - from.y)) >= cameraLeastMovePx ||
        effects.every(effect => effect.type !== 'scroll'),
      'a timer only lets go a view whose move never started': ({from, event, to}) =>
        event.type !== 'timeout' || from.kind === 'waiting' || to === from,
    },
  })
})
