import assert from 'node:assert/strict'
import {mock, test} from 'node:test'
import {blinkingLabels, hoppingLabels, jumpedItems, scopeSwitchChecks} from '../dist/src/checks/frame/scope-switch.js'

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

test('an item that fades out where it was and back in where it goes, drawn in no frame between, is drawn again, not moved', () => {
  const frames = [100, 100, undefined, undefined, 300, 300].map((y, index) => ({
    ms: index * 40,
    items: y === undefined ? {} : {row: [10, y, 200, 30]},
    // Fading out on the frame before the gap, and in on the frame after it.
    ...(index === 1 || index === 4 ? {fading: ['row']} : {}),
  }))
  assert.deepEqual(jumpedItems(frames, viewport), [])
  // Drawn whole either side of a blank frame, it jumps: the view was drawn blank, and then the new one at once.
  const blank = frames.map(({fading: _fading, ...frame}) => frame)
  assert.deepEqual(jumpedItems(blank, viewport), [{item: 'row', px: 200, ms: 120}])
})

test('a box that grows at once, its corner in place, jumps as one that moves at once does', () => {
  // A boundary, its top left still, its width gliding: it moves. Its width doubling in one frame: it jumps.
  const box = widths => widths.map((width, index) => ({ms: index * 16, items: {boundary: [10, 10, width, 300]}}))
  assert.deepEqual(jumpedItems(box([200, ...glide(200, 400, 25), 400]), viewport), [])
  assert.deepEqual(jumpedItems(box([200, 200, 200, 400, 400]), viewport), [{item: 'boundary', px: 200, ms: 16}])
})

/** A recording of labels, each by its key at its box (`[x, y]`), or hidden (undefined), a frame every 16 ms. */
const labelled = frames =>
  frames.map((labels, index) => ({
    ms: index * 16,
    items: {},
    labels: Object.fromEntries(Object.entries(labels).flatMap(([key, at]) => (at ? [[key, [at[0], at[1], 60, 20]]] : []))),
  }))

test('a label hidden mid-move and shown again blinks; one that arrives or leaves once does not', () => {
  const blinking = labelled([{pill: [0, 0]}, {pill: [0, 0]}, {}, {pill: [0, 0]}, {pill: [0, 0]}])
  assert.deepEqual(blinkingLabels(blinking), [{label: 'pill', changes: 2}])
  assert.deepEqual(blinkingLabels(labelled([{pill: [0, 0]}, {pill: [0, 0]}, {}, {}])), [])
  assert.deepEqual(blinkingLabels(labelled([{}, {}, {pill: [0, 0]}, {pill: [0, 0]}])), [])
})

test('a label that travels with its arrow moves; one that leaps along it in one frame hops', () => {
  const travelling = labelled(glide(0, 300, 25).map(x => ({pill: [x, 100]})))
  assert.deepEqual(hoppingLabels(travelling), [])
  const hopping = labelled([0, 2, 4, 6, 110, 112, 114].map(x => ({pill: [x, 100]})))
  assert.deepEqual(hoppingLabels(hopping), [{label: 'pill', px: 104, ms: 64}])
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

test('link-shape reads the routes drawn while a switch moves them, and fails a renderer whose routes are square at rest', async () => {
  const {runChecks} = await import('../dist/src/checks/runner.js')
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
  const square = 'M0,0 C0,33 0,67 0,100'
  // Mid-switch the route is blended point by point into a diagonal: from straight down to straight down further right.
  const slanted = 'M0,0 C10,30 20,60 30,90'
  const frames = [
    {ms: 0, items: {}, routes: {link: square}},
    {ms: 16, items: {}, routes: {link: slanted}},
    {ms: 600, items: {}, routes: {link: 'M60,0 C60,33 60,67 60,100'}},
  ]
  const driver = (resting, recorded = frames) => ({
    load: async () => ({capabilities: {changesScope: 'supported'}}),
    filter: async () => undefined,
    async measure(call) {
      if (call === 'frameState') return {waiting: false}
      if (call === 'motionStill') return true
      if (call === 'motionRead') return {frames: recorded, viewport}
      if (call === 'routes') return {count: 1, crossing: [], craft: [], shape: resting}
      return undefined
    },
    sleep: async () => undefined,
  })
  const [binding] = await runChecks(driver([]), subject, {checks: ['link-shape']})
  assert.equal(binding.status, 'fail', 'routes square at rest bind it')
  assert.match(binding.details[0], /^Switching from the Changes scope to All, 16 ms in, link runs diagonally/u)
  const [advice] = await runChecks(driver([{id: 'other', diagonal: [12]}]), subject, {checks: ['link-shape']})
  assert.equal(advice.status, 'advice', 'a renderer whose routes break the shape at rest is advised')
  assert.ok(advice.details.some(detail => detail.startsWith('Switching')))
  // Square in the scope it opens in, but slanted at rest in the one a switch lands in: that is resting, so advice.
  const landsSlanted = [...frames.slice(0, -1), {ms: 600, items: {}, routes: {link: 'M60,0 C70,30 80,60 90,90'}}]
  const [elsewhere] = await runChecks(driver([], landsSlanted), subject, {checks: ['link-shape']})
  assert.equal(elsewhere.status, 'advice', 'a route breaking the shape at rest in the other scope is read at rest')
  assert.match(elsewhere.details[0], /^At rest after switching from the Changes scope to All, link runs diagonally/u)
})
