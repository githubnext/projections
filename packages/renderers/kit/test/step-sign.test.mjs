import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {ValueList} from '../dist/react.js'
import {chipSign, drawsPrevious, growingItem, signGrowth, steppedChange, stepSign} from '../dist/react/step-sign.js'

test('a sign grows in whole steps from 0 to 1, and not at all when it is not a finite number', () => {
  assert.equal(signGrowth(0.5), 0.5)
  assert.equal(signGrowth(0.3), 19 / 64)
  assert.equal(signGrowth(-1), 0)
  assert.equal(signGrowth(2), 1)
  assert.equal(signGrowth(Number.NaN), 0)
})

test('only a changed item with a numeric sign, in a list that draws signs, outside a held pane, grows its sign', () => {
  assert.equal(stepSign({change: 'added', sign: 0.25}, undefined, true), 0.25)
  assert.equal(stepSign({change: 'added'}, undefined, true), undefined)
  assert.equal(stepSign({change: 'added', sign: 0.25}, undefined, false), undefined)
  assert.equal(stepSign({change: 'added', sign: 0.25}, 'after', true), undefined)
  assert.equal(stepSign({change: 'unchanged', sign: 0.25}, undefined, true), undefined)
  assert.equal(stepSign({sign: 0.25}, undefined, true), undefined)
})

test('an item whose sign has not grown is drawn unchanged, and only a growing item carries the growth', () => {
  assert.equal(steppedChange('removed', 0), 'unchanged')
  assert.equal(steppedChange('removed', 0.5), 'removed')
  assert.equal(steppedChange('removed', undefined), 'removed')
  assert.deepEqual(growingItem(undefined), {})
  assert.deepEqual(growingItem(0.5), {'data-projections-grows': '', style: {'--projections-grow': 0.5}})
})

test('a chip-layout item passes its own numeric sign only when its list draws signs', () => {
  assert.equal(chipSign({sign: 0.5}, true), 0.5)
  assert.equal(chipSign({sign: 0.5}, false), false)
  assert.equal(chipSign({}, true), true)
})

test('a modified item draws its previous value before its own only when its sign does not step', () => {
  const item = {change: 'modified', was: 'old', label: 'new'}
  assert.equal(drawsPrevious(item, 'modified', undefined, undefined), true)
  assert.equal(drawsPrevious(item, 'modified', undefined, 0), false)
  assert.equal(drawsPrevious(item, 'modified', undefined, 0.5), false)
  assert.equal(drawsPrevious(item, 'modified', 'after', undefined), false)
  assert.equal(drawsPrevious({label: 'new'}, 'modified', undefined, undefined), false)
})

for (const display of ['text', 'chips']) {
  test(`a stepping ${display} item with a previous value shows only its own, at every growth`, () => {
    for (const sign of [0, 0.5, 1]) {
      const list = renderToStaticMarkup(
        createElement(ValueList, {label: 'Fields', display, items: [{key: 'a', label: 'new', was: 'old', change: 'modified', sign}]}),
      )
      assert.match(list, /new/u, `sign ${sign}`)
      assert.doesNotMatch(list, /old|→/u, `sign ${sign}`)
    }
  })
}

test('at growth 0 an inline item keeps an empty sign box, and no other item does', () => {
  const list = sign =>
    renderToStaticMarkup(createElement(ValueList, {label: 'Fields', items: [{key: 'a', label: 'a', change: 'added', sign}]}))
  assert.match(list(0), /<span class="pk-value-sign" aria-hidden="true"><\/span>/u)
  assert.doesNotMatch(list(undefined), /pk-value-sign" aria-hidden="true"><\/span>/u)
})
