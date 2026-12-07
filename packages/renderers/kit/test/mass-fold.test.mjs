import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, extractionModel, foldMassChanges, foldMassSteps, kindNoun, massFoldMinimum} from '../dist/index.js'

// A schema in a database: `users` stays; `legacy` and its 14 tables (each with a column and a key to `users`) go.
const db = (entities, relationships) => ({protocolVersion: 0, schema: 'database/v0', entities, relationships})
const item = (id, kind) => ({id, kind, label: id})
const contains = (from, to) => ({id: `${from}>${to}`, kind: 'contains', from, to})
const legacy = Array.from({length: 14}, (_, index) => `legacy.t${String(index).padStart(2, '0')}`)
const before = db(
  [
    item('app', 'schema'),
    item('users', 'table'),
    item('legacy', 'schema'),
    ...legacy.flatMap(table => [item(table, 'table'), item(`${table}.id`, 'column')]),
  ],
  [
    contains('app', 'users'),
    ...legacy.flatMap(table => [
      contains('legacy', table),
      contains(table, `${table}.id`),
      {id: `${table}->users`, kind: 'foreign-key', from: table, to: 'users'},
    ]),
    // Two of the removed tables refer to each other.
    {id: 'pair', kind: 'foreign-key', from: legacy[0], to: legacy[1]},
  ],
)
const after = db([item('app', 'schema'), item('users', 'table'), item('legacy', 'schema')], [contains('app', 'users')])
const removed = (id, collection) => ({id, collection, before: [id], after: [], status: 'removed', correspondence: 'none'})
const removedRelationships = before.relationships.filter(row => row.id !== 'app>users')
const comparison = {
  protocolVersion: 0,
  changes: [
    ...before.entities.filter(row => row.id.startsWith('legacy.')).map(row => removed(row.id, 'entities')),
    ...removedRelationships.map(row => removed(row.id, 'relationships')),
  ],
  // The tables go in two steps; the fold goes with the first.
  steps: [
    {changes: [...legacy.slice(0, 7), ...legacy.slice(0, 7).map(table => `${table}.id`)]},
    {
      changes: [...legacy.slice(7), ...legacy.slice(7).map(table => `${table}.id`), ...removedRelationships.map(row => row.id)],
    },
  ],
}
const model = comparisonModel(before, after, comparison)
const fold = 'pk-mass:removed:table:legacy'

test('a dozen or more sibling items removed together fold into one card in their container, in the removed style', () => {
  assert.equal(massFoldMinimum, 12)
  const {model: folded, folds, folded: hidden} = foldMassChanges(model)
  assert.deepEqual([...folds.keys()], [fold])
  const card = folded.entities.find(row => row.id === fold)
  assert.equal(card.status, 'removed')
  assert.equal(card.after, undefined)
  assert.equal(card.before.kind, 'table')
  assert.equal(card.before.label, '14 tables removed')
  // The tables and their columns are gone from the model; the schemas and `users` stay.
  assert.deepEqual(folded.entities.map(row => row.id).toSorted(), ['app', 'legacy', 'users', fold].toSorted())
  assert.equal(hidden.get('legacy.t03.id'), fold)
  // The card sits in the schema the tables were in.
  const holder = folded.relationships.find(row => row.id === `${fold}:contains`)
  assert.deepEqual([holder.before.from, holder.before.to], ['legacy', fold])
  // Its keys to `users` are drawn once, from the card; the key between two folded tables is the card's own.
  const links = folded.relationships.filter(row => row.id.startsWith('pk-mass:link:'))
  assert.equal(links.length, 1)
  assert.deepEqual([links[0].before.from, links[0].before.to, links[0].status], [fold, 'users', 'removed'])
  assert.equal(hidden.get('pair'), fold)
  assert.equal(folded.entityRow.before.get(fold), fold)
  assert.equal(folded.entityRow.before.has('legacy.t03'), false)
  assert.equal(
    folded.before.entities.some(entity => entity.id === 'legacy.t03'),
    false,
  )
})

test("the card presents every item it folds, so the host's selection and focus of one find it", () => {
  const {folds} = foldMassChanges(model)
  const presents = new Set(folds.get(fold).presents)
  for (const table of legacy) {
    assert.ok(presents.has(table), table)
    assert.ok(presents.has(`${table}.id`), `${table}.id`)
    assert.ok(presents.has(`${table}->users`), `${table}->users`)
  }
  assert.ok(presents.has('pair'))
  assert.deepEqual(folds.get(fold).items, legacy)
})

test('the card and its links take the first step that changes what they stand for, and no other', () => {
  const {model: folded} = foldMassChanges(model)
  const [first, second] = folded.steps
  assert.deepEqual(first.entities, [fold])
  assert.ok(first.relationships.includes(`${fold}:contains`))
  assert.deepEqual(second.entities, [])
  assert.ok(second.relationships.includes('pk-mass:link:foreign-key:pk-mass:removed:table:legacy->users'))
  // A reversed schedule places them in its own first step.
  const reversed = foldMassSteps(model.steps.toReversed(), foldMassChanges(model))
  assert.ok(reversed[0].entities.includes(fold))
  assert.deepEqual(reversed[1].entities, [])
})

test('an open fold draws its items, and its card stays as the way to fold them again', () => {
  const {model: folded, folds, folded: hidden} = foldMassChanges(model, {open: new Set([fold])})
  assert.equal(folds.get(fold).open, true)
  assert.equal(hidden.size, 0)
  assert.equal(folded.entities.find(row => row.id === fold).before.label, 'Hide 14 removed tables')
  assert.ok(folded.entities.some(row => row.id === 'legacy.t03'))
  assert.ok(folded.relationships.some(row => row.id === 'legacy.t03->users'))
})

test("fewer than a dozen don't fold, nor does a single revision; additions fold as removals do", () => {
  assert.equal(foldMassChanges(model, {minimum: 15}).model, model)
  assert.equal(foldMassChanges(extractionModel(before)).folds.size, 0)
  const reversed = comparisonModel(after, before, {
    ...comparison,
    changes: comparison.changes.map(change => ({...change, before: change.after, after: change.before, status: 'added'})),
  })
  const {folds, model: folded} = foldMassChanges(reversed)
  const added = folded.entities.find(row => row.id === 'pk-mass:added:table:legacy')
  assert.equal(folds.size, 1)
  assert.equal(added.status, 'added')
  assert.equal(added.after.label, '14 tables added')
})

test("a fold counts in the definition's noun, else the renderer's, else the host's", () => {
  const {model: folded} = foldMassChanges(model, {
    noun: kind => kindNoun(kind, {table: {noun: {singular: 'relation', plural: 'relations'}}}),
  })
  assert.equal(folded.entities.find(row => row.id === fold).before.label, '14 relations removed')
  assert.deepEqual(kindNoun('table', undefined, {table: {singular: 'model', plural: 'models'}}), {singular: 'model', plural: 'models'})
  assert.deepEqual(kindNoun('table'), {singular: 'table', plural: 'tables'})
})

// A graph: 14 removed packages, each depended on by a different app, and 14 removed reports one service ran.
const graph = (entities, relationships) => ({protocolVersion: 0, schema: 'graph/v0', entities, relationships})
const numbered = prefix => Array.from({length: 14}, (_, index) => `${prefix}${index}`)
const edge = (from, to, kind = 'uses') => ({id: `${from}->${to}`, kind, from, to})
const removedAll = (from, to) =>
  comparisonModel(from, to, {
    protocolVersion: 0,
    changes: [
      ...from.entities.filter(row => !to.entities.some(other => other.id === row.id)).map(row => removed(row.id, 'entities')),
      ...from.relationships
        .filter(row => !to.relationships.some(other => other.id === row.id))
        .map(row => removed(row.id, 'relationships')),
    ],
    steps: [],
  })

test("items with no container fold only when they share their neighbours, so scattered removals don't", () => {
  const apps = numbered('app').map(id => item(id, 'app'))
  const packages = numbered('pkg').map(id => item(id, 'package'))
  const scattered = graph(
    [...apps, ...packages],
    packages.map((pkg, index) => edge(apps[index].id, pkg.id)),
  )
  assert.equal(foldMassChanges(removedAll(scattered, graph(apps, []))).folds.size, 0)
  // Items of one namespace, such as a schema's tables, fold whatever they reach.
  assert.deepEqual(
    [...foldMassChanges(removedAll(scattered, graph(apps, [])), {byNeighbours: false}).folds.values()].map(each => each.label),
    ['14 packages removed'],
  )
  // The same packages, all used by one app, fold.
  const shared = graph(
    [...apps, ...packages],
    packages.map(pkg => edge('app0', pkg.id)),
  )
  const {folds} = foldMassChanges(removedAll(shared, graph(apps, [])))
  assert.deepEqual(
    [...folds.values()].map(each => each.label),
    ['14 packages removed'],
  )
})

test('a relationship rewired from a folded item to one that stays keeps its new end, drawn on its own', () => {
  const reports = numbered('report').map(id => item(id, 'report'))
  const ends = [item('web', 'service'), item('db', 'database')]
  const from = graph(
    [...ends, ...reports],
    [...reports.map(report => edge(report.id, 'db', 'reads')), {id: 'feed', kind: 'reads', from: 'report0', to: 'db'}],
  )
  const to = graph(ends, [{id: 'feed', kind: 'reads', from: 'web', to: 'db'}])
  const rewired = comparisonModel(from, to, {
    protocolVersion: 0,
    changes: [
      ...reports.map(report => removed(report.id, 'entities')),
      ...reports.map(report => removed(`${report.id}->db`, 'relationships')),
      {id: 'feed', collection: 'relationships', before: ['feed'], after: ['feed'], status: 'modified', correspondence: 'exact'},
    ],
    steps: [],
  })
  const {model: folded, folded: hidden} = foldMassChanges(rewired)
  const feed = folded.relationships.find(row => row.id === 'feed')
  assert.equal(feed.before, undefined)
  assert.deepEqual([feed.after.from, feed.after.to, feed.status], ['web', 'db', 'added'])
  assert.equal(hidden.has('feed'), false)
})
