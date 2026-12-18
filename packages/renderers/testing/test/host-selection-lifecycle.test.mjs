// The lifecycle of a probe call waiting on a selection from the host (`measure/host-selection-lifecycle.ts`): it is
// answered only once the host's selection has arrived, the renderer has drawn it (where it says what it shows) and
// the settling frames have run, and a later call gives it up.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {hostSelectionMachine, hostSelectionStart} from '../dist/src/measure/host-selection-lifecycle.js'
import {settleFrames} from '../dist/src/constants.js'

const ids = ['a', 'b', null]
const events = [
  ...[1, 2].flatMap(wait => ids.map(id => ({type: 'wait', wait, id}))),
  ...ids.map(id => ({type: 'select', id})),
  ...ids.map(id => ({type: 'drawn', id})),
  {type: 'frame'},
]
const waiting = state => state.kind !== 'idle'
const resolves = effects => effects.filter(effect => effect.type === 'resolve')
const abandons = effects => effects.filter(effect => effect.type === 'abandon')
/** Whether what has been heard lets a call for `id` settle: the host's selection, and the renderer's if it says one. */
const ready = (state, id) => state.host === id && (state.drawn === undefined || state.drawn === id)

test('a call is answered once the selection has arrived and been drawn, after the settling frames', () => {
  explore(hostSelectionMachine, {
    from: hostSelectionStart,
    events,
    invariants: {
      'a call waits for the host only while its selection has not arrived': state => state.kind !== 'arriving' || state.host !== state.id,
      'a call waits for the renderer only while it says it shows another selection': state =>
        state.kind !== 'drawing' || (state.host === state.id && state.drawn !== undefined && state.drawn !== state.id),
      'a call settles only on what has been heard for it': state => state.kind !== 'settling' || ready(state, state.id),
      'settling counts fewer frames than it waits': state =>
        state.kind !== 'settling' || (state.frames >= 0 && state.frames < settleFrames),
      'only settling runs frames': state =>
        hostSelectionMachine.activities(state).some(activity => activity.type === 'frames') === (state.kind === 'settling'),
    },
    transitions: {
      'a call is answered only by the last of its settling frames': ({from, event, to, effects}) =>
        resolves(effects).length === 0 ||
        (event.type === 'frame' &&
          from.kind === 'settling' &&
          from.frames === settleFrames - 1 &&
          to.kind === 'idle' &&
          resolves(effects).length === 1 &&
          resolves(effects)[0].wait === from.wait),
      'a new call gives up the one still waiting, and only that one': ({from, event, effects}) =>
        event.type !== 'wait' ||
        (waiting(from) ? abandons(effects).length === 1 && abandons(effects)[0].wait === from.wait : abandons(effects).length === 0),
      'nothing but a new call gives a call up': ({event, effects}) => event.type === 'wait' || abandons(effects).length === 0,
      'a new call waits for what it asks for': ({event, to}) =>
        event.type !== 'wait' || (waiting(to) && to.wait === event.wait && to.id === event.id),
      'what is heard is kept, whatever waits': ({event, to}) =>
        (event.type !== 'select' || to.host === event.id) && (event.type !== 'drawn' || to.drawn === event.id),
    },
  })
})

test('a renderer that never says what it shows is waited for by the frames alone', () => {
  let state = hostSelectionMachine.transition(hostSelectionStart, {type: 'wait', wait: 1, id: 'a'}).state
  assert.equal(state.kind, 'arriving')
  state = hostSelectionMachine.transition(state, {type: 'select', id: 'a'}).state
  assert.equal(state.kind, 'settling')
})

test('a renderer that says what it shows is waited for until it shows the selection', () => {
  let state = hostSelectionMachine.transition(hostSelectionStart, {type: 'drawn', id: null}).state
  state = hostSelectionMachine.transition(state, {type: 'wait', wait: 1, id: 'a'}).state
  state = hostSelectionMachine.transition(state, {type: 'select', id: 'a'}).state
  assert.equal(state.kind, 'drawing')
  // No frames run while it waits: frames are only listed while settling.
  assert.equal(hostSelectionMachine.transition(state, {type: 'frame'}).state, state)
  state = hostSelectionMachine.transition(state, {type: 'drawn', id: 'a'}).state
  assert.equal(state.kind, 'settling')
})
