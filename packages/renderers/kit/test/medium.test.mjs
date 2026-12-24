import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {Medium} from '@githubnext/projections-renderer-sdk/react'
import {Control, DataTable, Fold, Interactive} from '../dist/react.js'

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

test('in a still image a fold says what it holds where its button was, with no glyph or Hide, and a table sorts nothing', () => {
  const still = element => renderToStaticMarkup(createElement(Medium, {value: 'static'}, element))
  const fold = still(createElement(Fold, {count: 3, noun: 'declarations', open: true, onToggle: () => undefined}))
  assert.doesNotMatch(fold, /<button|aria-expanded|data-projections-action|<svg|Hide/u)
  assert.match(fold, /<span class="pk-fold-button" data-still="">.*3 unchanged declarations/u)
  const columns = [{id: 'lines', label: 'Lines', sort: 'number', value: row => row.lines}]
  const rows = [{id: 'a', after: {lines: 1}}]
  const table = still(
    createElement(DataTable, {
      label: 'Files',
      columns,
      rows,
      onSortChange: () => undefined,
      sort: {column: 'lines', direction: 'descending'},
    }),
  )
  assert.doesNotMatch(table, /<button|pk-table-sort-mark/u)
  assert.match(table, /role="columnheader"[^>]*><span class="pk-table-text pk-label">Lines/u)
})

test("the kit's Control is a marked button in a live view, and its still form, or nothing, in a still image", () => {
  const control = still =>
    createElement(Control, {still, className: 'more', 'aria-expanded': false, onClick: () => undefined}, 'Show 3 more fields')
  const live = renderToStaticMarkup(control(createElement('span', null, '3 more fields')))
  assert.equal(
    live,
    '<button aria-expanded="false" type="button" class="pk-button more" data-projections-control="" data-projections-action=""><span class="pk-label">Show 3 more fields</span></button>',
  )
  const still = element => renderToStaticMarkup(createElement(Medium, {value: 'static'}, element))
  assert.equal(
    still(control(createElement('span', null, '3 more fields'))),
    '<span class="pk-control-still"><span>3 more fields</span></span>',
  )
  assert.equal(still(control(undefined)), '')
  // A conditional's false is nothing too, with no form to take room.
  assert.equal(still(control(false)), '')
})
