// A renderer frame's stalled resize (`fixtures/frame-stall.ts`): a frame laid out at a height its document doesn't have
// for a while is hidden for a rendering and shown again, as often as the stall lasts, and never left hidden.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {frameStallMachine} from '../dist/ui/fixtures/frame-stall.js'

const events = [{type: 'measured', stalled: true}, {type: 'measured', stalled: false}, {type: 'elapsed'}, {type: 'hidden'}, {type: 'stop'}]
const hides = effects => effects.filter(effect => effect.type === 'hide').length
const shows = effects => effects.filter(effect => effect.type === 'show').length

test('a stalled frame is hidden once it has stalled for a while, shown after a rendering, and never left hidden', () => {
  explore(frameStallMachine, {
    from: {kind: 'watching', episode: 0},
    events,
    // Episodes grow without bound; past a few, the states repeat.
    key: state => JSON.stringify({...state, episode: 'episode' in state ? Math.min(state.episode, 3) : undefined}),
    invariants: {
      'only a stalled frame waits out a stall': state =>
        frameStallMachine.activities(state).every(activity => activity.type !== 'machine.after' || state.kind === 'stalled'),
      'only a hidden frame waits for a rendering': state =>
        frameStallMachine.activities(state).every(activity => activity.type !== 'render' || state.kind === 'hiding'),
    },
    transitions: {
      'a frame is hidden only when its stall has lasted': ({from, event, effects}) =>
        !hides(effects) || (from.kind === 'stalled' && event.type === 'elapsed'),
      'a hidden frame is shown when it has been rendered, or when the stage stops': ({from, to, effects}) =>
        from.kind !== 'hiding' || to.kind === 'hiding' || shows(effects) === 1,
      'a frame is shown only after it was hidden': ({from, effects}) => !shows(effects) || from.kind === 'hiding',
      'a stopped stage watches nothing more': ({from, to}) => from.kind !== 'stopped' || to === from,
      "a late resize, which the frame's element hasn't been laid out at yet, is left alone": ({from, event, to}) =>
        !(event.type === 'measured' && !event.stalled) || from.kind === 'hiding' || ['watching', 'stopped'].includes(to.kind),
    },
    complete: true,
  })
})

test('a frame that stays stalled after it is shown again waits out a new stall before it is hidden again', () => {
  let state = {kind: 'watching', episode: 0}
  for (const event of [{type: 'measured', stalled: true}, {type: 'elapsed'}, {type: 'hidden'}, {type: 'measured', stalled: true}]) {
    state = frameStallMachine.transition(state, event).state
  }
  assert.deepEqual(state, {kind: 'stalled', episode: 2})
  assert.deepEqual(
    frameStallMachine.activities(state).map(activity => activity.key),
    ['stall:2'],
  )
})
