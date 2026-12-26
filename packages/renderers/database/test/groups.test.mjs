import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {comparisonModel, scheduleSteps, stepEmphasis} from '@githubnext/projections-renderer-kit'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {createNativeEngine} from '@githubnext/projections-engine/native'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {createDatabaseTransition} from '../node_modules/.cache/test/transition.js'
import {createDatabaseDiff} from '../node_modules/.cache/test/diff.js'
import {groupMetrics} from '../node_modules/.cache/test/constants.js'
import {DatabaseRenderer} from '../node_modules/.cache/test/view.js'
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

/** commerce's Before with billing.tax_rates, keeping its ID, in the namespace `to`. */
function movedInPlace(to) {
  return {
    ...commerceBefore,
    entities: commerceBefore.entities.map(entity =>
      entity.id === 'table:billing.tax_rates' ? {...entity, data: {...entity.data, namespace: to}} : entity,
    ),
  }
}

for (const to of ['reference', 'catalog']) {
  test(`a table that keeps its ID and moves to ${to} leaves one box and enters the other smoothly, held by one of them, both ways`, async () => {
    const moved = movedInPlace(to)
    for (const [a, b] of [
      [commerceBefore, moved],
      [moved, commerceBefore],
    ]) {
      const transition = await transitionOf(a, b, 1600)
      let previous
      let previousCard
      for (let index = 0; index <= 1000; index++) {
        const frame = transition(index / 1000)
        const card = frame.tables.find(table => table.change.id === 'table:billing.tax_rates')
        const cardStep = previousCard ? Math.hypot(card.box.x - previousCard.x, card.box.y - previousCard.y) : 0
        previousCard = card.box
        assert.ok(card && card.opacity > 0.99, `the moving table is drawn whole at ${index / 1000}`)
        const groups = new Map(frame.groups.map(group => [group.name, group]))
        const holding = ['billing', to].filter(name => groups.get(name) && inside(card.box, groups.get(name).box))
        assert.ok(holding.length > 0, `the moving table is in neither box at ${index / 1000}`)
        if (previous) {
          for (const name of new Set([...groups.keys(), ...previous.keys()])) {
            const [now, was] = [groups.get(name), previous.get(name)]
            const step = Math.abs((now?.opacity ?? 0) - (was?.opacity ?? 0))
            assert.ok(step < 0.1, `${name}'s box jumps from ${was?.opacity ?? 0} to ${now?.opacity ?? 0} at ${index / 1000}`)
            // A box glides no faster than the cards it holds: it carries the moving table as that table moves.
            const glide = Math.max(8, cardStep + 1)
            if (now && was) {
              assert.ok(Math.hypot(now.box.x - was.box.x, now.box.y - was.box.y) <= glide, `${name}'s box jumps at ${index / 1000}`)
            }
          }
        }
        previous = groups
      }
    }
  })
}

test("a namespace's box is at least as wide as its heading, and the frame holds it, however narrow", async () => {
  const name = 'billing_and_subscriptions_reporting_warehouse_archive'
  const rename = extraction => JSON.parse(JSON.stringify(extraction).replaceAll('"namespace":"billing"', `"namespace":"${name}"`))
  const {headingWidth} = await import('../node_modules/.cache/test/groups.js')
  const {createTextSizer} = await import('../node_modules/.cache/test/text.js')
  const sizer = createTextSizer(
    () => [],
    () => [],
  )
  for (const available of [390, 1600]) {
    const frame = (await transitionOf(rename(commerceBefore), rename(commerceAfter), available))(1)
    const box = frame.groups.find(group => group.name === name).box
    assert.ok(box.width >= headingWidth(sizer, name), `at ${available}px`)
    for (const group of frame.groups) assert.ok(group.box.x + group.box.width <= frame.width + 1e-6, `${group.name} at ${available}px`)
  }
})

test('a view change that reveals or hides tables keeps each visible one inside its namespace’s box, both ways', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const hidden = id => id.includes('audit.retention_policies') || id.includes('audit.event_payloads')
  // Two views of one schema: the narrower leaves out two of audit's three tables, so audit's box grows as they appear.
  const without = {
    ...commerceAfter,
    entities: commerceAfter.entities.filter(entity => !hidden(entity.id)),
    relationships: commerceAfter.relationships.filter(relationship => ![relationship.id, relationship.from, relationship.to].some(hidden)),
  }
  const a = (await transitionOf(without, without, 1600))(1)
  const b = (await transitionOf(commerceAfter, commerceAfter, 1600))(1)
  for (const [from, to] of [
    [a, b],
    [b, a],
  ]) {
    for (let index = 0; index <= 200; index++) {
      const frame = morphSchemaFrame(from, to, index / 200)
      const groups = new Map(frame.groups.map(group => [group.name, group.box]))
      for (const table of frame.tables) {
        const name = namespaceOf(table.entity)
        if (!name || table.opacity < 0.2) continue
        assert.ok(inside(table.box, groups.get(name)), `${table.change.id} outside ${name} at ${index / 200}`)
      }
    }
  }
})

test('the frame holds every link, brackets on their tracks included, in every frame and in the diff', async () => {
  const drizzle = step =>
    JSON.parse(
      readFileSync(
        new URL(`../../../extractors/drizzle-schema/tests/fixtures/expected/postgresql-1.0-step-${step}.json`, import.meta.url),
        'utf8',
      ),
    )
  const pairs = [
    ...['sql-commerce', 'sql-circulation', 'ecto-storefront'].map(name => [name, fixture(`${name}-before`), fixture(`${name}-after`)]),
    ['drizzle-library', drizzle(1), drizzle(2)],
  ]
  for (const [name, a, b] of pairs) {
    for (const available of [1100, 1600]) {
      const transition = await transitionOf(a, b, available)
      for (let index = 0; index <= 100; index++) {
        const frame = transition(index / 100)
        for (const link of frame.links) {
          for (const point of link.points) assert.ok(point.x <= frame.width + 1e-6, `${name} ${link.key} past the frame at ${index / 100}`)
        }
      }
      const model = comparisonModel(a, b, await engine.compare(a, b))
      const {frame} = createDatabaseDiff(model, {available})
      for (const link of frame.links) {
        for (const point of link.points) assert.ok(point.x <= frame.width + 1e-6, `${name} ${link.key} past the diff's frame`)
      }
    }
  }
})

test("a card in a namespace's box names that namespace to assistive technology; with one namespace, cards are named as before", async () => {
  const noop = () => undefined
  const markup = async (a, b) => {
    const model = comparisonModel(a, b, await engine.compare(a, b))
    const schedule = scheduleSteps(model)
    return renderToStaticMarkup(
      createElement(DatabaseRenderer, {
        init: {},
        model,
        comparing: true,
        progress: 1,
        highlighting: 0,
        direction: 1,
        schedule,
        rendererName: 'database',
        selectedId: null,
        onSelect: noop,
        onOpen: noop,
        reportSteps: noop,
        controls: {},
        declareControls: noop,
        emphasis: stepEmphasis(schedule, 1, 0),
        onAction: () => noop,
        options: {},
        viewport: undefined,
      }),
    )
  }
  const grouped = await markup(commerceBefore, commerceAfter)
  assert.match(grouped, /aria-label="Table billing\.invoices, in the billing schema"/u)
  assert.match(grouped, /aria-label="Table catalog\.tax_rates, in the catalog schema"/u)
  // The default schema's tables have no box, so they name none.
  assert.match(grouped, /aria-label="Table organizations"/u)
  const single = await markup(inNamespace(before, 'billing'), inNamespace(after, 'billing'))
  assert.doesNotMatch(single, /, in the billing schema"/u)
  assert.match(single, /aria-label="Table [^",]+"/u)
})
