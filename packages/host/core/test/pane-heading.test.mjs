import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {PaneLabel, resolveHostMessages} from '../dist/index.js'
import {HostMessagesContext} from '../dist/ui/index.js'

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

/** The text a heading draws of its revision, part by part: after what only assistive technology reads, and its side. */
const parts = html => [...(html.split('data-pane-revision=""')[1] ?? '').matchAll(/>([^<>]+)</gu)].map(match => match[1])

test("a heading draws a revision's facts, never reading its label back, and still says the label", () => {
  // A localized age the English pattern can't read: read back, it would be taken for part of the subject.
  const localized = 'main · "Dodaj logowanie" · 2 dni temu'
  const facts = {kind: 'branch', name: 'main', commit: '57b6e797', subject: 'Dodaj logowanie', date: '2026-11-18T12:00:00Z'}
  const html = renderToStaticMarkup(createElement(PaneLabel, {side: 'after', revision: facts}, localized))
  assert.deepEqual(parts(html), ['main', 'Dodaj logowanie'])
  assert.match(html, />After revision: main · &quot;Dodaj logowanie&quot; · 2 dni temu</u)
  assert.match(html, /title="main · &quot;Dodaj logowanie&quot; · 2 dni temu"/u)
  // Without facts the same label is read back as before, age and all.
  assert.deepEqual(parts(label('after', localized)), ['main', '&quot;Dodaj logowanie&quot; · 2 dni temu'])
  // A named ref without a subject keeps its short commit beside it.
  const ref = renderToStaticMarkup(
    createElement(PaneLabel, {side: 'before', revision: {kind: 'commit', name: 'HEAD~30', commit: `57b6e797${'0'.repeat(32)}`}}, 'x'),
  )
  assert.deepEqual(parts(ref), ['HEAD~30', '57b6e797'])
})

test("a heading words the working tree's facts in the host's messages", () => {
  const words = resolveHostMessages(undefined, {
    locale: 'pl',
    catalogs: {pl: {'revision.working-tree': 'Drzewo robocze', 'revision.uncommitted': 'niezatwierdzone zmiany'}},
  })
  const facts = {kind: 'working-tree', name: 'working-tree', uncommitted: true}
  const heading = createElement(PaneLabel, {side: 'after', revision: facts}, 'Drzewo robocze · niezatwierdzone zmiany')
  const html = renderToStaticMarkup(createElement(HostMessagesContext, {value: words}, heading))
  assert.deepEqual(parts(html), ['Drzewo robocze', 'niezatwierdzone zmiany'])
})
