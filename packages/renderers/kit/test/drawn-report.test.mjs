import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement, use} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {drawnItem, nothingDrawn} from '../dist/index.js'
import {DrawnContext, EntityCard} from '../dist/react.js'

test('an item draws one thing, a change when it is changed, and nothing while it is hidden', () => {
  assert.deepEqual(drawnItem(true), {items: 1, changes: 1})
  assert.deepEqual(drawnItem(false), {items: 1, changes: 0})
  // Hidden, it still reports, so a picture whose every item starts hidden says it draws nothing.
  assert.deepEqual(drawnItem(true, false), nothingDrawn)
})

test('what a card wholly faded out holds reports to no one', () => {
  const report = () => undefined
  const seen = []
  const Probe = () => {
    seen.push(use(DrawnContext))
    return null
  }
  const card = presence =>
    createElement(
      EntityCard,
      {id: `card-${presence}`, label: 'card', selected: false, onSelect: () => undefined, presence},
      createElement(Probe),
    )
  renderToStaticMarkup(createElement(DrawnContext, {value: report}, card(1), card(0)))
  assert.equal(seen[0], report)
  assert.notEqual(seen[1], report)
  assert.equal(typeof seen[1], 'function')
})
