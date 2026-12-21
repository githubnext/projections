// Whether a graph's move waits for the scope it heads to to be laid out again (`react/graph-canvas/relayout-wait.ts`).
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {relayoutWaitMachine, relayoutWaitStart} from '../dist/react/graph-canvas/relayout-wait.js'

// Layouts stand in for the transitions moved to: the machine only tells them apart.
const layouts = ['first', 'second']
const events = [...layouts.map(to => ({type: 'moving', to})), {type: 'asked'}, {type: 'landed'}, {type: 'laid'}]

test('a layout asked for mid-move is awaited until a layout lands, before or after the move does', () => {
  explore(relayoutWaitMachine, {
    from: relayoutWaitStart,
    events,
    complete: true,
    invariants: {
      'a move or a wait is for a layout moved to': state => state.kind === 'resting' || layouts.includes(state.to),
    },
    transitions: {
      'a layout asked for at rest is not awaited': ({from, event, to}) => event.type !== 'asked' || from.kind !== 'resting' || to === from,
      'a layout asked for mid-move is awaited for the layout moved to': ({from, event, to}) =>
        event.type !== 'asked' || from.kind !== 'moving' || (to.kind === 'awaiting' && to.to === from.to),
      'the move landing ends a move, not a wait': ({from, event, to}) =>
        event.type !== 'landed' || (from.kind === 'awaiting' ? to === from : to.kind === 'resting'),
      'a layout landing ends any move or wait': ({event, to}) => event.type !== 'laid' || to.kind === 'resting',
      'the move to the same layout going on changes nothing': ({from, event, to}) =>
        event.type !== 'moving' || from.kind === 'resting' || event.to !== from.to || to === from,
    },
  })
})

test('a relayout asked for mid-move that lands after the move is still awaited when it lands', () => {
  let state = relayoutWaitStart
  for (const event of [{type: 'moving', to: 'first'}, {type: 'asked'}, {type: 'landed'}]) {
    state = relayoutWaitMachine.transition(state, event).state
  }
  assert.deepEqual(state, {kind: 'awaiting', to: 'first'})
  state = relayoutWaitMachine.transition(state, {type: 'laid'}).state
  assert.deepEqual(state, relayoutWaitStart)
})
