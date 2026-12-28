import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {createNativeEngine} from '@githubnext/projections-engine/native'
import {comparisonModel, foldMassChanges, massFoldPrefix} from '@githubnext/projections-renderer-kit'
import {KindNouns} from '@githubnext/projections-renderer-kit/react'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {createDatabaseDiff} from '../node_modules/.cache/test/diff.js'
import {DatabaseRenderer} from '../node_modules/.cache/test/view.js'

const noop = () => undefined
const engine = createNativeEngine()
const load = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}`, import.meta.url), 'utf8'))
const before = load('prisma-partners-before.json'),
  after = load('prisma-partners-after.json')
const model = comparisonModel(before, after, await engine.compare(before, after))
const fold = `${massFoldPrefix}removed:table:table:/Bounty`
// The words the renderer declares for the kinds that fold (`nouns` in src/main.tsx).
const nouns = {
  table: {singular: 'table', plural: 'tables'},
  column: {singular: 'column', plural: 'columns'},
  index: {singular: 'index', plural: 'indexes'},
}
const noun = kind => nouns[kind]

test('tables removed together are drawn as one header-only card, their foreign keys once from it', () => {
  const whole = createDatabaseDiff(model, {available: 1300}).frame
  const {frame} = createDatabaseDiff(foldMassChanges(model, {noun, byNeighbours: false}).model, {available: 1300})
  const tables = frame.tables.map(table => table.change.id)
  // Two enums leave too: fewer than a dozen, so each keeps its own card.
  assert.deepEqual(tables.toSorted(), ['enum:CommissionStatus', 'enum:PayoutStatus', fold, 'table:/User', 'table:/Workspace'].toSorted())
  const card = frame.tables.find(table => table.change.id === fold)
  assert.equal(card.entity.label, '14 tables removed')
  assert.equal(card.columns.length, 0)
  assert.ok(card.box.height < card.header + 4, `a fold is its header alone: ${card.box.height}`)
  assert.ok(frame.height * 3 < whole.height, `${frame.height} against ${whole.height}`)
  // Program's foreign key to Workspace and Message's to User, each drawn once from the card's header to the key column.
  // The columns they hold typed by the enums, each drawn once from the header too.
  const links = frame.links.filter(link => link.dependent === fold)
  assert.deepEqual(links.map(link => [link.principal, link.principalColumn, link.dependentColumn, link.type]).toSorted(), [
    ['enum:CommissionStatus', undefined, undefined, 'enum'],
    ['enum:PayoutStatus', undefined, undefined, 'enum'],
    ['table:/User', 'column:table%3A%2FUser/id', undefined, undefined],
    ['table:/Workspace', 'column:table%3A%2FWorkspace/id', undefined, undefined],
  ])
})

const render = (props = {}) =>
  renderToStaticMarkup(
    // In the frame the kit draws it in, which words each kind as the renderer declares it.
    createElement(
      KindNouns,
      {value: noun},
      createElement(DatabaseRenderer, {
        init: {},
        model,
        direction: 1,
        onOpen: noop,
        reportSteps: noop,
        declareControls: noop,
        onAction: () => noop,
        viewport: undefined,
        schedule: [],
        progress: 1,
        highlighting: 1,
        emphasis: item => (item.status === 'unchanged' ? 0 : 1),
        comparing: true,
        diff: true,
        selectedId: null,
        hoveredId: null,
        onSelect: noop,
        controls: {},
        options: {},
        reducedMotion: true,
        locale: 'en',
        rendererName: 'database',
        ...props,
      }),
    ),
  )

test("a fold's card presents its tables to the host, in the removed style, and opens as an action", () => {
  const html = render()
  const card = html.match(new RegExp(`<section[^>]*data-entity-id="${fold}"[^>]*>`, 'u'))?.[0]
  assert.ok(card, 'the fold is drawn as a card')
  assert.match(card, /data-fold="closed"/u)
  assert.match(card, /data-projections-action=""/u)
  assert.match(card, /data-change="removed"/u)
  const aliases = JSON.parse(card.match(/data-entity-aliases="([^"]*)"/u)[1].replaceAll('&quot;', '"'))
  for (const id of ['table:/Program', 'table:/FraudAlert', 'column:table%3A%2FCommission/amount']) assert.ok(aliases.includes(id), id)
  assert.ok(html.includes('>14 tables removed<'))
  assert.ok(!html.includes('data-entity-id="table:/Program"'), 'a folded table draws no card of its own')
  // The host's selection of a folded table is shown on the card.
  assert.match(
    render({selectedId: 'table:/Program'}),
    new RegExp(`class="[^"]*database-mass-fold selected"[^>]*data-entity-id="${fold}"`, 'u'),
  )
  // A single revision folds nothing.
  assert.ok(!render({comparing: false, diff: false}).includes(massFoldPrefix))
})

test('columns and indexes removed together from a table that stays fold into one row each, after its other rows', async () => {
  const extraction = extra => {
    const entities = [
      {id: 'table:Links', kind: 'table', label: 'Links'},
      {id: 'column:Links.id', kind: 'column', label: 'id', data: {type: 'uuid', primaryKey: true}},
    ]
    const relationships = [{id: 'contains:Links.id', kind: 'contains', from: 'table:Links', to: 'column:Links.id'}]
    if (extra) {
      for (let index = 0; index < 13; index++) {
        const column = `column:Links.tracked${index}`
        const key = `index:IX_Links_tracked${index}`
        entities.push({id: column, kind: 'column', label: `tracked${index}`, data: {type: 'text'}})
        entities.push({id: key, kind: 'index', label: `IX_Links_tracked${index}`, data: {columns: [`tracked${index}`]}})
        relationships.push({id: `contains:${column}`, kind: 'contains', from: 'table:Links', to: column})
        relationships.push({id: `index:${key}`, kind: 'index', from: 'table:Links', to: key})
      }
    }
    return {protocolVersion: 0, schema: 'database/v0', entities, relationships}
  }
  const [from, to] = [extraction(true), extraction(false)]
  const folded = foldMassChanges(comparisonModel(from, to, await engine.compare(from, to)), {noun})
  const {frame} = createDatabaseDiff(folded.model, {available: 1300})
  const [table] = frame.tables
  assert.deepEqual(
    table.columns.map(row => [row.change.id, row.entity.label]),
    [
      ['column:Links.id', 'id'],
      [`${massFoldPrefix}removed:column:table:Links`, '13 columns removed'],
      [`${massFoldPrefix}removed:index:table:Links`, '13 indexes removed'],
    ],
  )
})

test('the Changes scope lays a card out as wide as All, which draws the same mass changes folded', async () => {
  const {changesScope, scopedModel} = await import('@githubnext/projections-renderer-kit')
  const {databaseContext} = await import('../node_modules/.cache/test/scope.js')
  const scope = changesScope(model, {query: '', changesOnly: true, ids: null})
  const scoped = scopedModel(model, new Set([...scope.shown, ...databaseContext(model, scope.changes)]), 'fold').model
  // Each card's width, as the markup draws it.
  const widths = html =>
    new Map(
      [...html.matchAll(/<section[^>]*data-entity-id="([^"]+)"[^>]*style="[^"]*width:([\d.]+)px/gu)].map(([, id, width]) => [
        id,
        Number(width),
      ]),
    )
  for (const diff of [true, false]) {
    const all = widths(render({diff}))
    const changes = widths(render({diff, model: scoped, scope: {...scope, all: model, folds: new Map()}}))
    const shared = [...changes].filter(([id]) => all.has(id))
    assert.ok(shared.length > 2, `${shared.length} cards both draw`)
    for (const [id, width] of shared) assert.equal(width, all.get(id), `${id}, ${diff ? 'diff' : 'animated'}`)
  }
})
