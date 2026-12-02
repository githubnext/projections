import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {MatrixGrid} from '../dist/react.js'
import {plain} from './markup.mjs'

const grid = props =>
  renderToStaticMarkup(
    createElement(MatrixGrid, {
      label: 'build runs',
      rows: {name: 'os', code: true, values: [{key: 'windows'}, {key: 'macos', change: 'added'}]},
      columns: {name: 'compiler', values: [{key: 'Transparent'}, {key: 'Background'}]},
      cell: (row, column) =>
        row === 'macos' && column === 'Background' ? null : {title: `${row} · ${column}`, ...(row === 'macos' ? {change: 'added'} : {})},
      ...props,
    }),
  )

test('a matrix names its axes once and marks each cell without repeating its headings', () => {
  const markup = grid()
  assert.match(markup, /<th scope="col" class="pk-matrix-corner pk-type-label">os × compiler<\/th>/u)
  assert.match(
    markup,
    /<span class="pk-matrix-cell" data-marked="" title="windows · Transparent"><span class="sr-only">windows · Transparent<\/span><\/span>/u,
  )
  // The row that arrives is a change region, said in words; the excluded combination is vacant.
  assert.match(
    markup,
    /<span class="pk-matrix-value pk-region" data-change="added"><span class="pk-label pk-diff-text" data-projections-identifier=""><span class="sr-only">Added: <\/span>macos/u,
  )
  assert.match(markup, /<span class="pk-matrix-cell" data-vacant=""><span class="sr-only">None<\/span><\/span>/u)
  // On screen the cells say nothing their headings say.
  const visible = plain(markup.replaceAll(/<span class="sr-only">.*?<\/span>/gu, ''))
  assert.equal(visible, 'os × compilerTransparentBackgroundwindowsmacos')
})

test('a cell with content of its own shows it, and the grid takes its own emphasis', () => {
  const markup = grid({emphasis: 0.5, cell: () => ({content: 'node 22'})})
  assert.match(markup, /^<figure class="pk-matrix" aria-label="build runs" style="--emphasis:0.5">/u)
  assert.match(markup, /<span class="pk-matrix-cell"><span class="pk-matrix-content pk-diff-text">node 22<\/span>/u)
})
