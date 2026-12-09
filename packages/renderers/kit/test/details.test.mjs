import {test} from 'node:test'
import assert from 'node:assert/strict'
import {detailField, detailLines, detailPassage, extractionModel, sidesOf} from '../dist/index.js'
import {selectionDetails} from '../dist/react/shell/details.js'

const rule = (id, data) => ({id, kind: 'rule', label: id, data})

test("a row's details say what changed in the kit's vocabulary: lines added, removed and reworded, values changed", () => {
  const before = rule('push', {covers: ['Asks before pushing', 'Never force-pushes'], model: 'gpt-4', prompt: 'Judge the reply.'})
  const after = rule('push', {covers: ['Asks before pushing to `main`', 'Explains each push'], model: 'gpt-5', prompt: 'Judge the reply.'})
  const row = {id: 'push', before, after, status: 'modified'}
  assert.deepEqual(detailLines(sidesOf(row, item => item.data.covers)), [
    {type: 'line', text: 'Asks before pushing to `main`', change: 'modified', before: 'Asks before pushing'},
    {type: 'line', text: 'Never force-pushes', change: 'removed'},
    {type: 'line', text: 'Explains each push', change: 'added'},
  ])
  assert.deepEqual(
    detailField(
      'Model',
      sidesOf(row, item => item.data.model),
      'code',
    ),
    {
      type: 'field',
      label: 'Model',
      value: 'gpt-5',
      font: 'code',
      change: 'modified',
      before: 'gpt-4',
    },
  )
  // A passage both sides word alike carries no old wording.
  assert.deepEqual(detailPassage(sidesOf(row, item => item.data.prompt)), {type: 'passage', text: 'Judge the reply.'})
  // A value only one side of the item has arrived or left.
  assert.equal(
    detailField(
      'Note',
      sidesOf(row, item => (item === after ? 'new' : undefined)),
    )?.change,
    'added',
  )
  assert.equal(
    detailField(
      'Note',
      sidesOf(row, () => undefined),
    ),
    undefined,
  )
})

test('an item added whole lists its details unmarked, as does an extraction', () => {
  const added = {id: 'new', after: rule('new', {covers: ['Asks first'], model: 'gpt-5'}), status: 'added'}
  assert.deepEqual(detailLines(sidesOf(added, item => item.data.covers)), [{type: 'line', text: 'Asks first'}])
  assert.equal(
    detailField(
      'Model',
      sidesOf(added, item => item.data.model),
    )?.change,
    undefined,
  )
  const model = extractionModel({protocolVersion: 0, schema: 'graph/v0', entities: [rule('a', {covers: ['One']})], relationships: []})
  assert.deepEqual(detailLines(sidesOf(model.entities[0], item => item.data.covers)), [{type: 'line', text: 'One'}])
})

test("the selection's details come from its row, or the row a selected part belongs to, and say none when the renderer has none", () => {
  const model = extractionModel({protocolVersion: 0, schema: 'graph/v0', entities: [rule('a', {covers: ['One']})], relationships: []})
  const seen = []
  const details = (row, context) => {
    seen.push([row.id, context.id, context.comparing, context.rendererName])
    return row.id === 'a' ? [{title: 'Covers', items: detailLines(sidesOf(row, item => item.data.covers))}] : undefined
  }
  const source = {model, controls: {}, rendererName: 'rules', speaks: true, partOf: id => (id === 'a/part' ? 'a' : undefined)}
  assert.deepEqual(selectionDetails(details, {...source, selected: 'a'}), {
    id: 'a',
    sections: [{title: 'Covers', items: [{type: 'line', text: 'One'}]}],
  })
  assert.deepEqual(selectionDetails(details, {...source, selected: 'a/part'})?.id, 'a/part')
  assert.deepEqual(seen, [
    ['a', 'a', false, 'rules'],
    ['a', 'a/part', false, 'rules'],
  ])
  assert.equal(selectionDetails(details, {...source, selected: null}), undefined)
  assert.equal(selectionDetails(details, {...source, selected: 'missing'}), undefined)
  assert.equal(selectionDetails(undefined, {...source, selected: 'a'}), undefined)
  assert.deepEqual(
    selectionDetails(() => undefined, {...source, selected: 'a'}),
    {id: 'a', sections: []},
  )
})
