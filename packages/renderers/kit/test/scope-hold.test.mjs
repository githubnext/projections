import {test} from 'node:test'
import assert from 'node:assert/strict'
import {nextScopeHold} from '../dist/scope-hold.js'

// The scale held across a switch between Changes and All: until the view has moved, or the switch is taken back.

const at = (held, view, switched = false, scope = 'all') =>
  nextScopeHold(held, {switched, scope, drawnScale: 0.5, lastLaid: 'changes'}, view)
const resting = {switching: false, moving: false}

test('a switch holds the scale until the view has moved to the new scope', () => {
  const held = at(undefined, {switching: true, moving: false, laidScope: 'changes'}, true)
  assert.deepEqual(held, {scope: 'all', scale: 0.5, moved: false, from: 'changes'})
  // Laid out, landed: the new layout is drawn, its move starts in the next render; held on.
  assert.equal(at(held, {...resting, laidScope: 'all'}), held)
  const moving = at(held, {switching: false, moving: true, laidScope: 'all'})
  assert.equal(moving?.moved, true)
  assert.equal(at(moving, {...resting, laidScope: 'all'}), undefined, 'let go once it has moved')
})

test('a switch taken back before its layout lands lets the scale go, as nothing moves', () => {
  // Changes to All, and back to Changes while All is laid out: the second switch began with Changes still drawn.
  const back = nextScopeHold(
    undefined,
    {switched: true, scope: 'changes', drawnScale: 0.5, lastLaid: 'changes'},
    {switching: true, moving: false, laidScope: 'changes'},
  )
  assert.ok(back)
  assert.equal(at(back, {switching: true, moving: false, laidScope: 'changes'}), back, 'held while laying out')
  assert.equal(at(back, {...resting, laidScope: 'changes'}), undefined, 'let go once nothing is laid out')
})

test('under reduced motion, where nothing moves, the scale is held until the next switch', () => {
  const held = at(undefined, {switching: true, moving: false, laidScope: 'changes'}, true)
  assert.equal(at(held, {...resting, laidScope: 'all'}), held)
  // A picture not laid out in the background (no laidScope) holds the same way.
  assert.equal(at(held, resting), held)
})

test("switched back mid-move, the last switch's move ending doesn't let go the scale held for the new one", () => {
  // Changes to All is moving (All's layout drawn) when the person switches back to Changes, which is laid out.
  const back = nextScopeHold(
    undefined,
    {switched: true, scope: 'changes', drawnScale: 0.5, lastLaid: 'all'},
    {switching: true, moving: true, laidScope: 'all'},
  )
  assert.ok(back)
  const stillAll = nextScopeHold(
    back,
    {switched: false, scope: 'changes', drawnScale: 0.5, lastLaid: 'all'},
    {
      switching: true,
      moving: true,
      laidScope: 'all',
    },
  )
  assert.equal(stillAll?.moved, false, "All's move isn't this switch's")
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
  assert.equal(moving?.moved, true)
})
