import {test} from 'node:test'
import assert from 'node:assert/strict'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {rowPlaces, runAttributes} from '../node_modules/.cache/test/row-edges.js'

const change = (id, status = 'unchanged') => ({id, status, before: [], after: []})
const row = (id, top, extra = {}) => ({change: change(id), top, height: 32, opacity: 1, ...extra})
const under = (rows, id) => 'data-run-under' in runAttributes(rowPlaces(rows).get(id))

test('a changed row under a changed row it meets starts its sides under the line that row draws', () => {
  const added = row('added', 64, {change: change('added', 'added')})
  assert.equal(under([row('modified', 32, {change: change('modified', 'modified')}), added], 'added'), true)
  // A column drawn modified through a key role it gains (`Now a foreign key to Order`) draws that line too.
  assert.equal(under([row('keyed', 32, {roleSource: 'orders.fk'}), added], 'added'), true)
  assert.equal(under([row('keyed', 32, {marker: {change: change('users.pk', 'added')}}), added], 'added'), true)
  // Under an unchanged row, or one it doesn't meet, the line above is its own rule.
  assert.equal(under([row('plain', 32), added], 'added'), false)
  assert.equal(under([row('modified', 0, {change: change('modified', 'modified')}), added], 'added'), false)
})
