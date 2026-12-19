import assert from 'node:assert/strict'
import {mock, test} from 'node:test'
import {jumpedItems, scopeSwitchChecks} from '../dist/src/checks/frame/scope-switch.js'

const viewport = {width: 800, height: 600}
/** A recording of one item at each of `ys` in turn, a frame every `ms`. */
const path = (ys, ms = 16, item = 'row') => ys.map((y, index) => ({ms: index * ms, items: {[item]: [10, y, 200, 30]}}))
/** `count` frames easing from `from` to `to`, as a glide draws them. */
const glide = (from, to, count) => Array.from({length: count + 1}, (_, index) => from + (to - from) * (1 - (1 - index / count) ** 3))

test('an item that takes most of a view change to cross its path moves; one that crosses it in a frame jumps', () => {
  assert.deepEqual(jumpedItems(path([100, ...glide(100, 300, 25), 300]), viewport), [])
  assert.deepEqual(jumpedItems(path([100, 100, 100, 300, 300]), viewport), [{item: 'row', px: 200, ms: 16}])
})

test('a quick move drawn through a few frames moves', () => {
  assert.deepEqual(jumpedItems(path([100, ...glide(100, 300, 4), 300]), viewport), [])
})

test('on a machine that paints few frames, a jump between close frames jumps; one between distant frames is not read', () => {
  assert.deepEqual(jumpedItems(path([100, 100, 300, 300], 150), viewport), [{item: 'row', px: 200, ms: 150}])
  assert.deepEqual(jumpedItems(path([100, 100, 300, 300], 400), viewport), [])
})

test('an item drawn at its new place for a frame, then back where it was before it moves there, jumps', () => {
  assert.deepEqual(jumpedItems(path([100, 300, 100, ...glide(100, 300, 25)]), viewport), [{item: 'row', px: 200, ms: 0}])
})

test('only items in view at either end that move at least a few pixels are read', () => {
  assert.deepEqual(jumpedItems(path([100, 104]), viewport), [], 'a nudge is no move')
  assert.deepEqual(jumpedItems(path([900, 1400]), viewport), [], 'out of view at both ends')
  assert.deepEqual(jumpedItems(path([500, 900]), viewport), [{item: 'row', px: 400, ms: 16}], 'leaving the view')
})

test('an item only one end draws arrives or leaves, which is not a jump', () => {
  const frames = [
    {ms: 0, items: {kept: [0, 0, 10, 10]}},
    {ms: 16, items: {kept: [0, 0, 10, 10], added: [0, 40, 10, 10]}},
  ]
  assert.deepEqual(jumpedItems(frames, viewport), [])
})

test('a switch whose new scope is still drawn busy when the wait ends fails as one that never lands', async () => {
  mock.timers.enable({apis: ['Date']})
  try {
    const extraction = ids => ({
      protocolVersion: 0,
      schema: 'graph/v0',
      entities: ids.map(id => ({id, kind: 'item', label: id})),
      relationships: [],
    })
    const subject = {
      mode: 'comparison',
      before: extraction(['b']),
      after: extraction(['a', 'b']),
      comparison: {
        protocolVersion: 0,
        changes: [{id: 'a', collection: 'entities', before: [], after: ['a'], status: 'added', correspondence: 'exact'}],
        steps: [{changes: ['a']}],
      },
    }
    const measured = []
    const driver = {
      load: async () => ({capabilities: {changesScope: 'supported'}}),
      filter: async () => undefined,
      async measure(call) {
        measured.push(call)
        if (call === 'frameState') return {waiting: true}
        if (call === 'motionRead') return {frames: [], viewport}
        return undefined
      },
      sleep: async ms => {
        mock.timers.tick(ms)
      },
    }
    const failures = await scopeSwitchChecks['scope-switch'](driver, subject, {modes: ['diff']})
    assert.equal(failures.length, 1)
    assert.match(
      failures[0],
      /^Switching from the Changes scope to All, the renderer still draws the new scope busy after 30 s: the switch never lands/u,
    )
    assert.equal(measured.at(-1), 'motionRead', 'the recording is ended')
  } finally {
    mock.timers.reset()
  }
})

test('a switch is read once the renderer has drawn it, and recorded until its view rests, however long that takes', async () => {
  mock.timers.enable({apis: ['Date']})
  try {
    const extraction = ids => ({
      protocolVersion: 0,
      schema: 'graph/v0',
      entities: ids.map(id => ({id, kind: 'item', label: id})),
      relationships: [],
    })
    const subject = {
      mode: 'comparison',
      before: extraction(['b']),
      after: extraction(['a', 'b']),
      comparison: {
        protocolVersion: 0,
        changes: [{id: 'a', collection: 'entities', before: [], after: ['a'], status: 'added', correspondence: 'exact'}],
        steps: [{changes: ['a']}],
      },
    }
    const measured = []
    let moving = 0
    const driver = {
      load: async () => ({capabilities: {changesScope: 'supported'}}),
      filter: async () => undefined,
      async measure(call) {
        measured.push(call)
        if (call === 'frameState') return {waiting: false}
        if (call === 'motionStart') moving = 3
        // Still moving for the first three reads after each switch, as on a machine stepping a long move.
        if (call === 'motionStill') return moving-- <= 0
        if (call === 'motionRead') return {frames: [], viewport}
        return undefined
      },
      sleep: async ms => {
        mock.timers.tick(ms)
      },
    }
    assert.deepEqual(await scopeSwitchChecks['scope-switch'](driver, subject, {modes: ['diff']}), [])
    const first = measured.slice(measured.indexOf('motionStart'), measured.indexOf('motionRead') + 1)
    assert.ok(first.indexOf('motionFrames') < first.indexOf('frameState'), 'drawn before it is read')
    assert.equal(first.filter(call => call === 'motionStill').length, 4, 'recorded until it rests')
  } finally {
    mock.timers.reset()
  }
})
