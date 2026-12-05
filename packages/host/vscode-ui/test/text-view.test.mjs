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
  assert.match(markup, /data-summary-sentence="">Summary: Added in this change · 2 jobs\.</u)
})
