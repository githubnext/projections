import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {Fold} from '../dist/react.js'

const label = props =>
  /class="pk-fold-label">([^<]*)</u.exec(renderToStaticMarkup(createElement(Fold, {onToggle: () => undefined, ...props})))?.[1]

test('a fold of one says its declared singular, and of more its plural', () => {
  assert.equal(label({count: 1, noun: 'events', singular: 'event'}), '1 unchanged event')
  assert.equal(label({count: 3, noun: 'events', singular: 'event'}), '3 unchanged events')
  assert.equal(label({count: 1, noun: 'events', singular: 'event', open: true}), 'Hide 1 unchanged event')
  // Without a declared singular the noun is said as given, never derived.
  assert.equal(label({count: 1, noun: 'events'}), '1 unchanged events')
  assert.equal(label({count: 1, kind: 'event'}), 'event (1) unchanged')
})
