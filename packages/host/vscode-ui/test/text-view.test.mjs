import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {subjectRows, summaryFigures} from '@githubnext/projections-host'
import {VscodeTextView} from '../dist/views/text.js'

test("the text view's summary says a change added what the projection describes, as the summary bar does", () => {
  const job = id => ({id, kind: 'job', label: id})
  const before = {
    protocolVersion: 0,
    schema: 'dag/v0',
    presence: 'absent',
    entities: [],
    relationships: [],
    missingInputs: ['.github/workflows/ci.yml'],
  }
  const after = {protocolVersion: 0, schema: 'dag/v0', presence: 'present', entities: [job('build'), job('test')], relationships: []}
  const changes = after.entities.map(({id}) => ({
    id,
    collection: 'entities',
    status: 'added',
    correspondence: 'none',
    before: [],
    after: [id],
  }))
  const subject = {
    mode: 'comparison',
    before,
    after,
    comparison: {protocolVersion: 0, changes, steps: [{changes: changes.map(change => change.id)}]},
  }
  const markup = renderToStaticMarkup(
    createElement(VscodeTextView, {
      subject,
      rows: subjectRows(subject),
      progress: 1,
      selectedId: null,
      onSelect: () => undefined,
      summary: summaryFigures(subject),
    }),
  )
  // No renderer names the kind, so it is written as written.
  assert.match(markup, /data-summary-sentence="">Summary: Added in this change · job \(2\)\.</u)
})

test('with no figures, the text view still says the subject is absent, as the summary bar does', () => {
  const extraction = {protocolVersion: 0, schema: 'dag/v0', presence: 'absent', entities: [], relationships: [], missingInputs: ['ci.yml']}
  const subject = {mode: 'extraction', extraction}
  const props = {subject, rows: [], progress: 1, selectedId: null, onSelect: () => undefined}
  assert.match(renderToStaticMarkup(createElement(VscodeTextView, {...props, summary: []})), /Summary: Not in this revision\./u)
  // Without a summary (the bar is off), no sentence.
  assert.doesNotMatch(renderToStaticMarkup(createElement(VscodeTextView, props)), /data-summary-sentence/u)
})
