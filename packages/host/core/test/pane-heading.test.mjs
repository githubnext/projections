import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {PaneLabel} from '../dist/index.js'

const label = (side, children, style) => renderToStaticMarkup(createElement(PaneLabel, {side, style}, children))
test("a PaneLabel's heading takes the label's own colour, which a host's style.color sets", () => {
  const html = label('before', '2749e6e7 · "Add auth"', {color: 'rgb(1, 2, 3)'})
  assert.match(html, /color:rgb\(1, 2, 3\)/u)
  // Neither the side nor the revision sets a colour of its own: both inherit the label's.
  for (const span of html.match(/<span[^>]*data-pane-(?:side|revision)[^>]*>(?:<span[^>]*>)*/gu)) {
    assert.doesNotMatch(span, /color:(?!inherit)/u, span)
  }
  assert.doesNotMatch(html, /--ph-pane-chip|--ph-utility-muted/u)
})

test("a saved comparison's side-prefixed label leaves its side to the heading", () => {
  const html = label('before', 'Before · 2749e6e7')
  assert.match(html, /data-pane-revision="".*>2749e6e7</u)
  // Not drawn, read or shown on hover twice.
  assert.doesNotMatch(html, /Before · /u)
  assert.match(html, />Before revision: 2749e6e7</u)
  // A pane holding the other side (a swapped pair) keeps its label whole.
  assert.match(label('before', 'After · d0c4770e'), /After · d0c4770e/u)
})
