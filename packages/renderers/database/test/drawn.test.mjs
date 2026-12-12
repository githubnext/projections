import {test} from 'node:test'
import assert from 'node:assert/strict'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {schemaDrawn} from '../node_modules/.cache/test/drawn.js'

const change = (id, status = 'unchanged') => ({id, status, before: [], after: []})
const column = (id, extra = {}) => ({change: change(id), opacity: 1, ...extra})
const table = (id, columns, opacity = 1) => ({change: change(id), opacity, columns})
const frame = ({tables = [], links = [], tags = []}) => ({tables, links, tags})

test('a schema draws its present cards, rows and admitted tags, each changed by what it presents', () => {
  const users = table('users', [column('users.id'), column('users.team')])
  const teams = table('teams', [column('teams.id')])
  assert.deepEqual(schemaDrawn(frame({tables: [users, teams]}), new Set()), {items: 5, changes: 0})
  // A foreign key that only moves is read at the tables it joins.
  const moved = {key: 'users.team->teams.id', status: 'added', opacity: 1, dependent: 'users', principal: 'teams'}
  assert.deepEqual(schemaDrawn(frame({tables: [users, teams], links: [moved]}), new Set()), {items: 5, changes: 2})
  // A column whose key role or key constraint changed is drawn as a change.
  const keyed = table('users', [
    column('users.id', {marker: {change: change('users.pk', 'modified')}}),
    column('users.team', {roleSource: 'fk'}),
  ])
  assert.deepEqual(schemaDrawn(frame({tables: [keyed]}), new Set()), {items: 3, changes: 2})
  // Only the tags the list has a place for are drawn, and nothing wholly faded out is.
  const tags = [
    {change: change('a', 'added'), opacity: 1},
    {change: change('b', 'added'), opacity: 1},
    {change: change('c', 'removed'), opacity: 0},
  ]
  assert.deepEqual(schemaDrawn(frame({tables: [table('gone', [], 0)], tags}), new Set(['b', 'c'])), {items: 1, changes: 1})
})
