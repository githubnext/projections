// The lifecycle of a picture laid out for each scope in the background (`react/scope-layout-lifecycle.ts`).
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {scopeLayoutMachine, scopeLayoutStart} from '../dist/react/scope-layout-lifecycle.js'

const scopes = ['changes', 'all']
const events = scopes.flatMap(scope => [
  {type: 'asked', scope},
  {type: 'laid', scope},
])

test('a scope switch rests on the old layout until the layout of the scope last asked for arrives', () => {
  explore(scopeLayoutMachine, {
    from: scopeLayoutStart('changes'),
    events,
    invariants: {
      'a switch under way waits for a scope': state => state.kind === 'resting' || scopes.includes(state.to),
    },
    transitions: {
      'asking for the scope a picture rests on changes nothing': ({from, event, to}) =>
        event.type !== 'asked' || from.kind !== 'resting' || event.scope !== from.scope || to === from,
      'asking for another scope keeps the old layout drawn while the new one is laid out': ({from, event, to}) =>
        event.type !== 'asked' ||
        from.kind !== 'resting' ||
        event.scope === from.scope ||
        (to.kind === 'laying' && to.from === from.scope && to.to === event.scope),
      'switching back before the new layout arrives waits for the scope last asked for, on the same old layout': ({from, event, to}) =>
        event.type !== 'asked' || from.kind !== 'laying' || (to.kind === 'laying' && to.from === from.from && to.to === event.scope),
      'only the layout waited for lands the switch': ({from, event, to}) =>
        event.type !== 'laid' ||
        from.kind !== 'laying' ||
        (event.scope === from.to ? to.kind === 'resting' && to.scope === event.scope : to === from),
      'a layout arriving at rest changes nothing': ({from, event, to}) => event.type !== 'laid' || from.kind !== 'resting' || to === from,
    },
  })
})

test('switching to All and back before All is laid out lands on the Changes layout, not All', () => {
  let state = scopeLayoutStart('changes')
  for (const event of [
    {type: 'asked', scope: 'all'},
    {type: 'asked', scope: 'changes'},
    {type: 'laid', scope: 'all'},
  ]) {
    state = scopeLayoutMachine.transition(state, event).state
  }
  assert.deepEqual(state, {kind: 'laying', from: 'changes', to: 'changes'})
  state = scopeLayoutMachine.transition(state, {type: 'laid', scope: 'changes'}).state
  assert.deepEqual(state, {kind: 'resting', scope: 'changes'})
})
