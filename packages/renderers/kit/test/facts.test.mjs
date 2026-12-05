import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {Fact, Facts, Field, Fields, ValueChange, ValueList, ValueMark} from '../dist/react.js'
import {DiffEmphasis} from '../dist/react/shell/frame.js'
import {plain} from './markup.mjs'

const html = element => renderToStaticMarkup(element)

test('facts are human labels in the UI font, each with its value and an optional note beside it', () => {
  const markup = html(createElement(Facts, null, createElement(Fact, {label: 'Steps', meta: 'and 8 run steps'}, 'actions/checkout@v5')))
  assert.match(markup, /^<dl class="pk-facts" data-label-font="text"><div class="pk-fact"><dt class="pk-type-label">Steps<\/dt><dd>/u)
  assert.doesNotMatch(markup, /data-projections-identifier/u)
  assert.match(markup, /<span class="pk-fact-meta">and 8 run steps<\/span><\/dd>/u)
  assert.match(html(createElement(Fact, {label: 'Steps', meta: '1 run step'})), /<span class="pk-fact-meta" data-alone="">/u)
  // Raw data keys keep their code names, on the same rules.
  assert.match(
    html(createElement(Fields, null, createElement(Field, {name: 'timeoutMinutes'}, '40'))),
    /class="pk-fields pk-facts" data-label-font="code"/u,
  )
})

test('a fact that leaves is struck through and said', () => {
  const markup = html(createElement(Fact, {label: 'Container', change: 'removed', emphasis: 0.5}, 'node:22'))
  assert.match(
    markup,
    /<div class="pk-fact" style="--emphasis:0.5"><dt class="pk-type-label"><del class="pk-value-mark" data-change="removed">/u,
  )
  assert.match(markup, /<dd><del class="pk-value-mark" data-change="removed">node:22<\/del><\/dd>/u)
  assert.equal(plain(markup), 'Removed: Containernode:22')
})

test('a value list is text: changed items marked inline with their sign, none boxed', () => {
  const markup = html(
    createElement(ValueList, {
      label: 'Steps',
      code: true,
      items: [
        {key: 'a', label: 'checkout@v5'},
        {key: 'b', label: 'setup-node@v5', change: 'added'},
        {key: 'c', label: 'cache@v3', change: 'removed'},
        {key: 'd', label: 'upload@v4', was: 'upload@v3', change: 'modified'},
      ],
    }),
  )
  assert.match(markup, /^<ul class="pk-value-list" data-layout="inline" data-separator="comma" aria-label="Steps">/u)
  assert.doesNotMatch(markup, /pk-chip|pk-change-pill/u)
  assert.match(
    markup,
    /<ins class="pk-value-mark" data-change="added"><span class="sr-only">Added: <\/span><span class="pk-value-sign" aria-hidden="true">\+<\/span><span data-projections-identifier="">setup-node@v5<\/span><\/ins>/u,
  )
  assert.match(markup, /<del class="pk-value-mark" data-change="removed">/u)
  assert.equal(plain(markup), 'checkout@v5Added: +setup-node@v5Removed: −cache@v3Modified: was upload@v3→, now upload@v4')
})

test('a value list follows the emphasis around it unless given its own, and can be chips', () => {
  assert.doesNotMatch(html(createElement(ValueList, {label: 'x', items: [{key: 'a', label: 'a', change: 'added'}]})), /--emphasis/u)
  assert.match(html(createElement(ValueList, {label: 'x', emphasis: 0, items: []})), /style="--emphasis:0"/u)
  const chips = html(
    createElement(ValueList, {
      label: 'x',
      display: 'chips',
      code: true,
      emphasis: 0.5,
      items: [{key: 'a', label: 'b', was: 'a', change: 'modified'}],
    }),
  )
  assert.match(chips, /class="pk-chip" data-change="modified" data-chip-change="modified" style="--emphasis:0.5"/u)
  assert.match(chips, /pk-value-change/u)
  assert.match(chips, /data-projections-identifier/u)
})

test("in the diff a value list marks its items at the host's emphasis, even inside an unchanged card", () => {
  const modified = [{key: 'a', label: 'b', was: 'a', change: 'modified'}]
  // An unchanged card sets its emphasis to 0; the list sets the host's own, so its modified item is marked.
  const inCard = html(
    createElement(
      DiffEmphasis,
      {value: 1},
      createElement('li', {className: 'pk-entity-card', style: {'--emphasis': 0}}, createElement(ValueList, {label: 'x', items: modified})),
    ),
  )
  assert.match(inCard, /<ul class="pk-value-list"[^>]*style="--emphasis:1"/u)
  assert.match(inCard, /data-change="removed"[\s\S]*data-change="added"/u)
  // Highlighting off draws it plain; a list's own emphasis wins; chips take it too.
  assert.match(
    html(createElement(DiffEmphasis, {value: 0}, createElement(ValueList, {label: 'x', items: modified}))),
    /style="--emphasis:0"/u,
  )
  assert.match(
    html(createElement(DiffEmphasis, {value: 1}, createElement(ValueList, {label: 'x', emphasis: 0.5, items: modified}))),
    /style="--emphasis:0.5"/u,
  )
  assert.match(
    html(createElement(DiffEmphasis, {value: 1}, createElement(ValueList, {label: 'x', display: 'chips', items: modified}))),
    /class="pk-chip" data-change="modified"[^>]*style="--emphasis:1"/u,
  )
})

test('a selectable value is a part of its unit', () => {
  const markup = html(
    createElement(ValueList, {
      label: 'x',
      onSelect: () => undefined,
      selectedId: 'tool:a',
      items: [{key: 'a', label: 'a', entityId: 'tool:a'}],
    }),
  )
  assert.match(
    markup,
    /<button type="button" class="pk-value-select pk-part selected" data-entity-id="tool:a" aria-pressed="true">a<\/button>/u,
  )
})

test('a value change as text has no pills', () => {
  const markup = html(createElement(ValueChange, {before: '8.x', after: '10.x', variant: 'text', code: true}))
  assert.match(html(createElement(ValueChange, {before: 'a', after: 'b', variant: 'text', className: 'x'})), /class="pk-value-change x"/u)
  assert.match(markup, /^<span class="pk-value-change" data-variant="text"><del class="pk-value-mark" data-change="removed">/u)
  assert.doesNotMatch(markup, /pk-change-pill/u)
  assert.equal(plain(markup), 'was 8.x→, now 10.x')
})

test('one value marks its own change, or is the value alone', () => {
  assert.equal(html(createElement(ValueMark, null, 'a')), 'a')
  assert.equal(
    html(createElement(ValueMark, {change: 'removed', sign: false, emphasis: 0.2}, 'a')),
    '<del class="pk-value-mark" data-change="removed" style="--emphasis:0.2"><span class="sr-only">Removed: </span>a</del>',
  )
})
