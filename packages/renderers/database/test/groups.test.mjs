import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {comparisonModel, scheduleSteps} from '@githubnext/projections-renderer-kit'
import {createNativeEngine} from '@githubnext/projections-engine/native'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {createDatabaseTransition} from '../node_modules/.cache/test/transition.js'
import {createDatabaseDiff} from '../node_modules/.cache/test/diff.js'
import {groupMetrics} from '../node_modules/.cache/test/constants.js'
import {before, after} from './fixtures.mjs'

const engine = createNativeEngine()
const fixture = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
const [commerceBefore, commerceAfter] = [fixture('sql-commerce-before'), fixture('sql-commerce-after')]
const namespaceOf = entity => entity.data?.namespace ?? ''

async function transitionOf(a, b, available) {
  const model = comparisonModel(a, b, await engine.compare(a, b))
  return createDatabaseTransition(model, scheduleSteps(model), {available})
}

/** `extraction` with every table, view and enum in the namespace `name` (null: none). */
function inNamespace(extraction, name) {
  return {
    ...extraction,
    entities: extraction.entities.map(entity =>
      ['table', 'view', 'enum'].includes(entity.kind) ? {...entity, data: {...entity.data, namespace: name}} : entity,
    ),
  }
}

const inside = (box, group) =>
  box.x >= group.x - 1e-6 &&
  box.y >= group.y - 1e-6 &&
  box.x + box.width <= group.x + group.width + 1e-6 &&
  box.y + box.height <= group.y + group.height + 1e-6
const overlaps = (a, b) =>
  a.x < b.x + b.width - 1e-6 && b.x < a.x + a.width - 1e-6 && a.y < b.y + b.height - 1e-6 && b.y < a.y + a.height - 1e-6
/** A frame's geometry: every card's box and every link's points. */
const geometry = frame => ({
  width: frame.width,
  height: frame.height,
  tables: frame.tables.map(table => [table.change.id, table.box, table.opacity]),
  links: frame.links.map(link => [link.key, link.points, link.sides]),
})

test('a schema in one namespace, or in none, draws exactly as it would without namespaces', async () => {
  const plain = await transitionOf(before, after, 1100)
  for (const name of ['billing', null]) {
    const named = await transitionOf(inNamespace(before, name), inNamespace(after, name), 1100)
    for (const progress of [0, 0.3, 0.5, 0.8, 1]) {
      const frame = named(progress)
      assert.deepEqual(frame.groups, [])
      assert.deepEqual(geometry(frame), geometry(plain(progress)), `${name ?? 'null'} at ${progress}`)
    }
  }
})

// 390: a phone, which stacks; 1220: stacked links' lanes; 1600: ranked columns.
for (const available of [390, 1220, 1600]) {
  test(`at ${available}px, scrubbed finely, every visible card stays in its namespace's box, boxes never overlap and nothing jumps`, async () => {
    const transition = await transitionOf(commerceBefore, commerceAfter, available)
    const step = 0.001
    let previous
    for (let index = 0; index * step <= 1 + 1e-9; index++) {
      const progress = Math.min(1, index * step)
      const frame = transition(progress)
      const groups = new Map(frame.groups.map(group => [group.name, group]))
      assert.deepEqual([...groups.keys()].toSorted(), ['audit', 'billing', 'catalog', 'fulfillment'])
      for (const table of frame.tables) {
        const name = namespaceOf(table.entity)
        if (!name) {
          for (const group of groups.values()) {
            assert.ok(!overlaps(table.box, group.box), `${table.change.id} in ${group.name} at ${progress}`)
          }
          continue
        }
        if (table.opacity < 0.05) continue
        assert.ok(inside(table.box, groups.get(name).box), `${table.change.id} outside ${name} at ${progress}`)
      }
      const visible = [...groups.values()].filter(group => group.opacity > 0.05)
      for (const [at, a] of visible.entries()) {
        for (const b of visible.slice(at + 1)) assert.ok(!overlaps(a.box, b.box), `${a.name} and ${b.name} overlap at ${progress}`)
      }
      // Whatever moves glides: between two samples a thousandth apart, nothing travels more than a few pixels.
      if (previous) {
        for (const table of frame.tables) {
          const was = previous.tables.get(table.change.id)
          if (was) assert.ok(Math.hypot(table.box.x - was.x, table.box.y - was.y) < 8, `${table.change.id} jumps at ${progress}`)
        }
        for (const group of frame.groups) {
          const was = previous.groups.get(group.name)
          if (was) assert.ok(Math.hypot(group.box.x - was.x, group.box.y - was.y) < 8, `${group.name}'s box jumps at ${progress}`)
        }
      }
      previous = {
        tables: new Map(frame.tables.map(table => [table.change.id, table.box])),
        groups: new Map(frame.groups.map(group => [group.name, group.box])),
      }
    }
  })
}

test("tables without a namespace come first, then the namespace the most other namespaces' keys reference", async () => {
  const frame = (await transitionOf(commerceBefore, commerceAfter, 1600))(1)
  const top = name => frame.groups.find(group => group.name === name).box.y
  const unnamed = frame.tables.filter(table => !namespaceOf(table.entity))
  assert.ok(unnamed.length > 0)
  for (const table of unnamed) assert.ok(table.box.y + table.box.height < Math.min(...frame.groups.map(group => group.box.y)))
  // Over both stages, catalog takes 7 keys from other namespaces and billing 6; audit and fulfillment none, so by name.
  assert.deepEqual(
    frame.groups.toSorted((a, b) => top(a.name) - top(b.name)).map(group => group.name),
    ['catalog', 'billing', 'audit', 'fulfillment'],
  )
})

test('each namespace is ranked by its own keys: a key from another namespace puts no table in a later column', async () => {
  const frame = (await transitionOf(commerceBefore, commerceAfter, 1600))(1)
  assert.equal(frame.mode, 'columns')
  const card = id => frame.tables.find(table => table.change.id === id).box
  // billing.customers references organizations, catalog.products references organizations too: each is first in its box.
  assert.equal(card('table:billing.customers').x, card('table:organizations').x)
  assert.equal(card('table:catalog.products').x, card('table:organizations').x)
  // The key between them, in one column, loops out right of both cards, as a self key does.
  const key = frame.links.find(link => link.dependent === 'table:billing.customers' && link.principal === 'table:organizations')
  assert.deepEqual(key.sides, ['right', 'right'])
  assert.equal(key.shape, 'orthogonal')
  assert.ok(frame.width >= Math.max(...frame.tables.map(table => table.box.x + table.box.width)) + groupMetrics.pad)
})

test('the diff draws each namespace round the union of both revisions’ tables', async () => {
  const model = comparisonModel(commerceBefore, commerceAfter, await engine.compare(commerceBefore, commerceAfter))
  const {frame} = createDatabaseDiff(model, {available: 1600})
  const groups = new Map(frame.groups.map(group => [group.name, group.box]))
  assert.deepEqual([...groups.keys()].toSorted(), ['audit', 'billing', 'catalog', 'fulfillment'])
  for (const table of frame.tables) {
    const name = namespaceOf(table.entity)
    if (name) assert.ok(inside(table.box, groups.get(name)), `${table.change.id} outside ${name}`)
  }
  // The removed billing.tax_rates and the added catalog.tax_rates each in their own revision's namespace.
  assert.ok(inside(frame.tables.find(table => table.change.id === 'table:billing.tax_rates').box, groups.get('billing')))
  assert.ok(inside(frame.tables.find(table => table.change.id === 'table:catalog.tax_rates').box, groups.get('catalog')))
})
