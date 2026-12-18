import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {Medium} from '@githubnext/projections-renderer-sdk/react'
import {Interactive} from '../dist/react.js'

/** A control and its static form, drawn for `medium` (or outside any `Medium`). */
const drawn = (medium, still) => {
  const control = createElement(Interactive, still === undefined ? {} : {still}, createElement('button', {type: 'button'}, 'Show all'))
  return renderToStaticMarkup(medium === undefined ? control : createElement(Medium, {value: medium}, control))
}

test("a kit control draws in an interactive view and gives way to its static form in a static one, by the SDK's one medium", () => {
  assert.equal(drawn(undefined), '<button type="button">Show all</button>')
  assert.equal(drawn('interactive'), '<button type="button">Show all</button>')
  assert.equal(drawn('static'), '')
  const words = createElement('span', null, '28 unchanged packages')
  assert.equal(drawn('static', words), '<span>28 unchanged packages</span>')
  assert.equal(drawn('interactive', words), '<button type="button">Show all</button>')
})

test('a static form can be SVG, as the control it stands for can', () => {
  const glyph = createElement(Interactive, {still: createElement('text', null, '28')}, createElement('g', {role: 'button'}))
  const svg = medium => renderToStaticMarkup(createElement('svg', null, createElement(Medium, {value: medium}, glyph)))
  assert.equal(svg('static'), '<svg><text>28</text></svg>')
  assert.equal(svg('interactive'), '<svg><g role="button"></g></svg>')
})
