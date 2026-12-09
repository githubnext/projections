import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {stepEmphasis} from '@githubnext/projections-renderer-kit'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {matchRegistrations} from '../node_modules/.cache/test/registrations.js'
import {createDiDiff} from '../node_modules/.cache/test/diff-model.js'
import {unitFacets} from '../node_modules/.cache/test/facets.js'
import {unitStatusParts} from '../node_modules/.cache/test/diff.js'
import {createDiTransition} from '../node_modules/.cache/test/transition.js'
import {buildDiModel} from '../node_modules/.cache/test/model.js'
import {DependencyInjectionRenderer} from '../node_modules/.cache/test/renderer.js'
import {compared, scheduleSteps} from './engine.mjs'
import {loadPair} from './fixtures.mjs'

const noop = () => undefined
const entry = (id, implementation, lifetime = 'transient') => ({
  id,
  implementationId: `implementation:${implementation}`,
  implementation,
  lifetime,
  resolved: false,
})
const shape = rows => rows.map(row => [row.entry.implementation, row.status])
const listed = card => card.listing.rows.map(({row}) => row)
const configure = 'service:Gateway:IConfigureOptions<ForwardedHeadersOptions>:unkeyed'
const filters = 'service:Gateway:IStartupFilter:unkeyed'

test('registrations are matched across revisions by implementation in order, never by position', () => {
  const [a, b, c] = [entry('r0', 'A'), entry('r1', 'B'), entry('r2', 'C')]
  // Appended: the first stays, the new one is added.
  assert.deepEqual(shape(matchRegistrations([a], [entry('r0', 'A'), entry('r1', 'B', 'singleton')])), [
    ['A', 'unchanged'],
    ['B', 'added'],
  ])
  // Inserted in the middle: only it is added, though every later registration's positional ID shifted.
  assert.deepEqual(shape(matchRegistrations([a, entry('r1', 'C')], [entry('r0', 'A'), entry('r1', 'B'), entry('r2', 'C')])), [
    ['A', 'unchanged'],
    ['B', 'added'],
    ['C', 'unchanged'],
  ])
  // Removed from the middle, and a lifetime changed in place.
  assert.deepEqual(shape(matchRegistrations([a, b, c], [entry('r0', 'A'), entry('r1', 'C', 'scoped')])), [
    ['A', 'unchanged'],
    ['B', 'removed'],
    ['C', 'modified'],
  ])
  // Replaced in a gap: the removed come first, then the added.
  assert.deepEqual(shape(matchRegistrations([a, b, c], [entry('r0', 'A'), entry('r1', 'D'), entry('r2', 'C')])), [
    ['A', 'unchanged'],
    ['B', 'removed'],
    ['D', 'added'],
    ['C', 'unchanged'],
  ])
})

test('a service registered more than once lists every registration, the last marked resolved', () => {
  const {after} = loadPair('forwarded-headers')
  const unit = buildDiModel(after).units.find(item => item.id === configure)
  assert.deepEqual(
    unit.entries.map(item => [item.implementation, item.lifetime, item.resolved]),
    [
      ['ForwardedHeadersOptionsSetup', 'transient', false],
      ['ConfigureForwardedHeadersOptions', 'singleton', true],
    ],
  )
})

test('appending a registration reads as one added row, not a swap, a lifetime change or a count change (bitwarden #8917)', async () => {
  const {before, after} = loadPair('forwarded-headers')
  const {model} = await compared(before, after)
  const diff = createDiDiff(model)
  const card = diff.units.find(unit => unit.id === configure)
  assert.deepEqual(shape(listed(card)), [
    ['ForwardedHeadersOptionsSetup', 'unchanged'],
    ['ConfigureForwardedHeadersOptions', 'added'],
  ])
  assert.deepEqual(unitFacets(card.before, card.after), [])
  assert.deepEqual(
    unitStatusParts({...card, rows: listed(card)}).map(part => part.label),
    ['Registration added'],
  )
  // The inserted startup filter is the only change among its service's registrations.
  assert.deepEqual(shape(listed(diff.units.find(unit => unit.id === filters))), [
    ['HostFilteringStartupFilter', 'unchanged'],
    ['ProxyHeadersStartupFilter', 'added'],
    ['ForwardedHeadersStartupFilter', 'unchanged'],
  ])
  const html = renderToStaticMarkup(
    createElement(DependencyInjectionRenderer, {
      init: {},
      model,
      comparing: true,
      diff: true,
      comparisonMode: 'diff',
      progress: 1,
      highlighting: 1,
      direction: 1,
      schedule: [],
      selectedId: null,
      onSelect: noop,
      onOpen: noop,
      reportSteps: noop,
      reportLegend: noop,
      controls: {},
      declareControls: noop,
      emphasis: stepEmphasis([], 1, 1),
      onAction: () => noop,
      options: {},
      reducedMotion: false,
      locale: 'en-US',
    }),
  )
  // Nothing struck through or swapped: the setup row is plain, the new one marked added, and the resolved note is on it.
  assert.doesNotMatch(html, /Registration count|Transient → Singleton|class="di-was"/u)
  assert.match(html, /<g class="di-row-registration" data-entity-id="[^"]*IConfigureOptions[^"]*registration:1" data-change="added"/u)
  assert.match(html, /<text[^>]*>Added<\/text>/u)
  assert.match(
    html,
    /aria-label="Inspect implementation ConfigureForwardedHeadersOptions, registration 2 of 2 of [^"]*, resolved[^"]*, Added"/u,
  )
  assert.match(html, /aria-label="Inspect implementation ForwardedHeadersOptionsSetup, registration 1 of 2 of [^"]*, Transient"/u)
})

test('a listing card keeps its size while its added row fades in over its own step', async () => {
  const {before, after} = loadPair('forwarded-headers')
  const {model} = await compared(before, after)
  const transition = createDiTransition(model, scheduleSteps(model))
  const at = progress => transition(progress).units.find(unit => unit.id === configure)
  const rows = progress => at(progress).listing.rows.map(row => [row.entry.implementation, row.opacity, row.resolved])
  assert.deepEqual(rows(0), [
    ['ForwardedHeadersOptionsSetup', 1, 1],
    ['ConfigureForwardedHeadersOptions', 0, 0],
  ])
  assert.deepEqual(rows(1), [
    ['ForwardedHeadersOptionsSetup', 1, 0],
    ['ConfigureForwardedHeadersOptions', 1, 1],
  ])
  assert.equal(at(0).height, at(1).height)
  assert.ok(at(0).height > transition.height)
})
