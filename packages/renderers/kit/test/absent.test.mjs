import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {AbsentDomain} from '../dist/react.js'
import {plain} from './markup.mjs'

const workflow = '.github/workflows/v2-router.yml'
/** The absent state's heading and sentence, as text. */
const state = props => {
  const markup = renderToStaticMarkup(createElement(AbsentDomain, props))
  const [, title, body] = /<h3>(.*)<\/h3><p>(.*)<\/p>/u.exec(markup) ?? []
  return [plain(title ?? ''), plain(body ?? '').replaceAll('&#x27;', "'")]
}

test('a pane without what the projection describes says whether the change adds or removes it', () => {
  const added = {change: 'added', missing: [workflow]}
  assert.deepEqual(state({presence: added, side: 'before', noun: 'workflow'}), [
    'Workflow not added yet',
    "v2-router.yml doesn't exist at this revision. This change adds it.",
  ])
  const removed = {change: 'removed', missing: [workflow]}
  assert.deepEqual(state({presence: removed, side: 'after', noun: 'workflow'}), [
    'Workflow removed',
    "v2-router.yml doesn't exist at this revision. This change removes it.",
  ])
  const absent = {change: 'absent', missing: [workflow]}
  for (const side of ['before', 'after', undefined]) {
    assert.deepEqual(state({presence: absent, side, noun: 'workflow'}), [
      'No workflow at this revision',
      "v2-router.yml doesn't exist at this revision.",
    ])
  }
  // The file is named by its last segment, its full path a tooltip.
  assert.match(
    renderToStaticMarkup(createElement(AbsentDomain, {presence: added, side: 'before'})),
    /title="\.github\/workflows\/v2-router\.yml"/u,
  )
})

test('without a noun the titles still say what happened, and several inputs are listed', () => {
  assert.deepEqual(state({presence: {change: 'added', missing: ['a/b.yml']}, side: 'before'})[0], 'Not added yet')
  assert.deepEqual(state({presence: {change: 'removed', missing: ['a/b.yml']}, side: 'after'})[0], 'Removed')
  assert.deepEqual(state({presence: {change: 'absent', missing: ['a/b.yml']}, side: undefined})[0], 'Not in this revision')
  assert.deepEqual(
    state({presence: {change: 'added', missing: ['schema/', 'a/b.prisma', 'c.prisma', 'd.prisma']}, side: 'before', noun: 'API'}),
    ['API not added yet', "schema, b.prisma, c.prisma and 1 more don't exist at this revision. This change adds them."],
  )
})
