// A held renderer frame (the before pane kept while one frame shows) is sent nothing to draw, so its renderer lays
// nothing out for a pane nobody sees; shown again, it catches up with only what changed meanwhile.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explore} from '@githubnext/projections-machine/testing'
import {frameHold, holdParts, shownFrame} from '../dist/frame/hold.js'
import {setup} from './renderer-frame-setup.mjs'

const capabilities = {changeHighlighting: 'supported', filter: true, hover: true, annotations: true}
const environment = colorMode => ({theme: {colorMode, tokens: {}}, reducedMotion: false, locale: 'en'})
const progress = value => ({progress: value, highlighting: 1, direction: 1})
/** The messages that make a renderer draw, and so lay out: everything but its protocol's answers and the viewport. */
const drawing = sent => sent.filter(message => !['viewport', 'document'].includes(message.type))

test('a held frame records what changes, in catch-up order, and catches up with it once shown', () => {
  explore(frameHold, {
    from: shownFrame,
    events: [{type: 'hold'}, {type: 'release'}, ...holdParts.map(part => ({type: 'changed', part}))],
    key: state => (state.kind === 'held' ? `held:${state.behind.join(',')}` : 'shown'),
    invariants: {
      'a part is behind once, in catch-up order': state =>
        state.kind !== 'held' || state.behind.join(',') === holdParts.filter(part => state.behind.includes(part)).join(','),
    },
    transitions: {
      'release catches up with exactly what is behind': ({from, event, effects}) =>
        event.type !== 'release' ||
        from.kind !== 'held' ||
        (from.behind.length === 0 ? effects.length === 0 : effects.length === 1 && effects[0].parts === from.behind),
      'only release catches up': ({event, effects}) => event.type === 'release' || effects.length === 0,
    },
    complete: true,
  })
})

test('a held frame is sent nothing to draw, and shown again gets the latest of only what changed, once', () => {
  const {frame, sent, answer, init} = setup()
  answer({type: 'ready', capabilities})
  frame.setHeld(true)
  const held = sent.length
  // Another pair, scope, options, theme, selection, hover, markers and progress, some changing twice.
  frame.setInit(init(2), progress(0.5))
  frame.setInit(init(3), progress(0.5))
  frame.setProgress(progress(1))
  frame.setOptions({relationships: 'all'})
  frame.setOptions({relationships: 'depends-on'})
  frame.filter({query: '', changesOnly: false, ids: null, scope: null})
  frame.setEnvironment(environment('dark'))
  frame.select('a')
  frame.hover('a')
  frame.annotations([{id: 'a', count: 2}])
  frame.action('fit')
  frame.scroll({x: 0, y: 40})
  assert.deepEqual(drawing(sent.slice(held)), [], 'nothing reaches a held frame')

  frame.setHeld(false)
  const caughtUp = drawing(sent.slice(held))
  assert.deepEqual(
    caughtUp.map(message => message.type),
    ['init', 'options', 'filter', 'select', 'hover', 'annotations', 'progress'],
  )
  const [documents, options] = caughtUp
  assert.equal(documents.extraction.generation, 3, 'the latest documents')
  assert.equal(documents.theme.colorMode, 'dark', 'with the environment as it is now')
  assert.deepEqual(options.options, {relationships: 'depends-on'})
  assert.equal(caughtUp.at(-1).progress, 1)

  // Shown, it is sent each change as before; held and shown again with nothing changed, it is sent nothing.
  const shown = sent.length
  frame.setOptions({relationships: 'all'})
  assert.deepEqual(
    sent.slice(shown).map(message => message.type),
    ['options'],
  )
  frame.setHeld(true)
  frame.setHeld(false)
  assert.equal(sent.length, shown + 1)
})

test('shown again after a change of theme alone, a held frame gets the environment, not the documents', () => {
  const {frame, sent, answer} = setup()
  answer({type: 'ready', capabilities})
  frame.setHeld(true)
  const held = sent.length
  frame.setEnvironment(environment('dark'))
  frame.setHeld(false)
  assert.deepEqual(
    drawing(sent.slice(held)).map(message => message.type),
    ['environment'],
  )
})

test('a frame held before its renderer is ready is sent everything once shown, as a renderer that just became ready', () => {
  const {frame, sent, answer, init} = setup({held: true})
  answer({type: 'ready', capabilities})
  frame.setInit(init(2))
  frame.setOptions({relationships: 'all'})
  assert.deepEqual(drawing(sent), [], 'nothing reaches it while held')
  frame.setHeld(false)
  const types = drawing(sent).map(message => message.type)
  assert.equal(types[0], 'init')
  assert.equal(drawing(sent)[0].extraction.generation, 2)
  assert.ok(types.includes('options'))
  assert.equal(types.filter(type => type === 'init').length, 1)
})
