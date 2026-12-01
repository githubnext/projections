import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {categoriesOf, countFact, languageCategory} from '../dist/index.js'
import {useCategories} from '../dist/react.js'

const tool = (name, kind) => ({id: `tool:${name}`, label: name, data: {kind}})
const rows = [
  {id: 'a', before: tool('ls', 'shell'), after: tool('ls', 'shell')},
  {id: 'b', before: tool('git', 'vcs')},
  {id: 'c', before: tool('cat', 'shell'), after: tool('cat', 'shell')},
  {id: 'd', after: tool('jq', 'json')},
  {id: 'e', before: tool('gh', 'vcs'), after: tool('gh', 'vcs')},
]
const kindOf = item => item.data.kind

test('categories rank over both revisions, so one that leaves keeps its color and its place', () => {
  const {palette, color, legend} = categoriesOf(rows, kindOf, {title: 'Tool kinds'})
  // shell: 4 items over both revisions, vcs 3 (one only in Before), json 1.
  assert.deepEqual(
    palette.ranked.map(entry => [entry.category.key, entry.weight]),
    [
      ['shell', 4],
      ['vcs', 3],
      ['json', 1],
    ],
  )
  assert.deepEqual(
    legend.items.map(item => item.label),
    ['shell', 'vcs', 'json'],
  )
  assert.equal(legend.title, 'Tool kinds')
  assert.match(color('vcs'), /^var\(--projections-chart-\d+\)$/u)
  assert.notEqual(color('vcs'), color('shell'))
  assert.equal(color('unknown'), 'var(--projections-color-border-emphasis)')
  // After alone would weigh vcs by its one remaining tool.
  const afterOnly = categoriesOf(
    rows.map(row => ({after: row.after})),
    kindOf,
    {title: 'Tool kinds'},
  )
  assert.equal(afterOnly.palette.entry('vcs').weight, 1)
})

test('a weight ranks by size, a language category takes its language color, and undefined has no category', () => {
  const sized = categoriesOf(rows, kindOf, {title: 'Kinds', weight: item => (item.label === 'jq' ? 100 : 1)})
  assert.equal(sized.palette.ranked[0].category.key, 'json')
  const languages = categoriesOf(
    [{before: {name: 'TypeScript'}, after: {name: 'TypeScript'}}, {after: {name: 'notes'}}],
    item => (item.name === 'notes' ? undefined : languageCategory(item.name)),
    {title: 'Languages'},
  )
  assert.deepEqual(
    languages.palette.ranked.map(entry => entry.category.key),
    ['TypeScript'],
  )
  assert.equal(languages.palette.ranked[0].slot, 0, 'a language keeps its own color')
})

test('useCategories adds a swatch marked as a categorical color', () => {
  let swatch
  function Probe() {
    swatch = useCategories(rows, kindOf, {title: 'Tool kinds'}).swatch('shell')
    return null
  }
  renderToStaticMarkup(createElement(Probe))
  assert.match(
    renderToStaticMarkup(swatch),
    /^<span class="pk-swatch" data-projections-category="shell" data-size="sm" style="background:var\(--projections-chart-\d+\)" aria-hidden="true"><\/span>$/u,
  )
})

test('a count fact counts distinct keys on After, with what the comparison added and removed', () => {
  const noun = {singular: 'tool kind', plural: 'tool kinds'}
  const kinds = countFact(rows, {id: 'kinds', noun, key: kindOf, description: 'Kinds of tool the agent can call.', tone: 'modified'})
  assert.deepEqual(kinds, {
    type: 'fact',
    id: 'kinds',
    count: 3,
    noun,
    tone: 'modified',
    ids: ['tool:ls', 'tool:cat', 'tool:jq', 'tool:gh'],
    added: 1,
    description: 'Kinds of tool the agent can call.',
  })
  // By default each row counts once by its ID: git left, jq arrived.
  const tools = countFact(rows, {id: 'tools', noun: {singular: 'tool', plural: 'tools'}})
  assert.equal(tools.count, 4)
  assert.equal(tools.added, 1)
  assert.equal(tools.removed, 1)
  // A key can leave items out; nothing counted has no tone and no ids.
  const none = countFact(rows, {id: 'none', noun, key: () => undefined, tone: 'removed'})
  assert.deepEqual(none, {type: 'fact', id: 'none', count: 0, noun})
  // One extraction (each row the same item in both revisions) adds and removes nothing.
  const one = countFact(
    rows.filter(row => row.after).map(row => ({id: row.id, before: row.after, after: row.after})),
    {id: 'kinds', noun, key: kindOf},
  )
  assert.equal(one.count, 3)
  assert.equal(one.added, undefined)
  assert.equal(one.removed, undefined)
})
