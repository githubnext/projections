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
import {moveFailures} from './stacking.mjs'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'

const engine = createNativeEngine()
const fixture = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
const [commerceBefore, commerceAfter] = [fixture('sql-commerce-before'), fixture('sql-commerce-after')]
const namespaceOf = entity => entity.data?.namespace ?? ''

async function transitionOf(a, b, available, options = {}) {
  const model = comparisonModel(a, b, await engine.compare(a, b))
  return createDatabaseTransition(model, scheduleSteps(model), {available, ...options})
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

/** How far the card that moved most between two frames' cards (by ID) moved, of those drawn in both. */
function fastestCard(earlier, later) {
  const steps = [...later].map(([id, box]) => {
    const was = earlier.get(id)
    return was ? Math.hypot(box.x - was.x, box.y - was.y) : 0
  })
  return Math.max(0, ...steps)
}

// reference: a namespace of its own; catalog: the next box up; fulfillment: past billing's neighbours, the far box.
for (const to of ['reference', 'catalog', 'fulfillment']) {
  test(`a table that keeps its ID and moves to ${to} glides from one box to the other, drawn on top with its links, both ways`, async () => {
    const {layered} = await import('../node_modules/.cache/test/stacking.js')
    const moved = movedInPlace(to)
    const mover = 'table:billing.tax_rates'
    for (const available of [390, 1600]) {
      for (const [a, b] of [
        [commerceBefore, moved],
        [moved, commerceBefore],
      ]) {
        const [source, destination] = a === commerceBefore ? ['billing', to] : [to, 'billing']
        const transition = await transitionOf(a, b, available)
        assert.equal(transition.models.length, 2, 'the move is one step')
        const where = progress => `${available}px, ${source} to ${destination}, ${progress}`
        const frames = []
        let previous
        let previousCards
        for (let index = 0; index <= 1000; index++) {
          const progress = index / 1000
          const frame = transition(progress)
          frames.push([where(progress), frame])
          const visible = frame.tables.filter(table => table.opacity > 0)
          const groups = new Map(frame.groups.map(group => [group.name, group]))
          // Wholly present all the way: it travels, never fading out and back in.
          const card = visible.find(table => table.change.id === mover)
          assert.equal(card?.opacity, 1, `drawn whole at ${where(progress)}`)
          // At rest (either end, or held there), in its box; moving, in transit over the others with its links (decision
          // 0114).
          const {from: start, to: next, mix} = frame.stage
          if (mix <= 0 || mix >= 1 || start === next) {
            const name = progress < 0.5 ? source : destination
            assert.ok(groups.get(name) && inside(card.box, groups.get(name).box), `outside ${name} at ${where(progress)}`)
          } else {
            const {transit} = layered(frame)
            assert.deepEqual(
              transit.tables.map(table => table.change.id),
              [mover],
              `on top at ${where(progress)}`,
            )
            const own = frame.links.filter(link => link.dependent === mover || link.principal === mover).map(link => link.key)
            assert.deepEqual(
              transit.links.map(link => link.key),
              own,
              `its links on top with it at ${where(progress)}`,
            )
          }
          const cards = new Map(visible.map(table => [table.change.id, table.box]))
          if (previous) {
            // A box glides no faster than the cards drawn in both frames.
            const cardStep = fastestCard(previousCards, cards)
            for (const name of new Set([...groups.keys(), ...previous.keys()])) {
              const [now, was] = [groups.get(name), previous.get(name)]
              const step = Math.abs((now?.opacity ?? 0) - (was?.opacity ?? 0))
              assert.ok(step < 0.1, `${name}'s box jumps from ${was?.opacity ?? 0} to ${now?.opacity ?? 0} at ${progress}`)
              if (now && was) {
                const glide = Math.hypot(now.box.x - was.box.x, now.box.y - was.box.y)
                assert.ok(glide <= Math.max(8, cardStep + 1), `${name}'s box jumps at ${available}px, ${progress}`)
              }
            }
          }
          previous = groups
          previousCards = cards
        }
        // Cards keep apart at rest, and pass over one another only on top while they move.
        assert.deepEqual(moveFailures(frames), [])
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

const noop = () => undefined
/** The view's markup at After, or in the diff (`diff`). */
async function markup(a, b, diff = false) {
  const model = comparisonModel(a, b, await engine.compare(a, b))
  const schedule = scheduleSteps(model)
  return renderToStaticMarkup(
    createElement(DatabaseRenderer, {
      init: {},
      model,
      comparing: true,
      diff,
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

test("a card in a namespace's box names that namespace to assistive technology; with one namespace, cards are named as before", async () => {
  const grouped = await markup(commerceBefore, commerceAfter)
  assert.match(grouped, /aria-label="Table billing\.invoices, in the billing schema"/u)
  assert.match(grouped, /aria-label="Table catalog\.tax_rates, in the catalog schema"/u)
  // The default schema's tables have no box, so they name none.
  assert.match(grouped, /aria-label="Table organizations"/u)
  const single = await markup(inNamespace(before, 'billing'), inNamespace(after, 'billing'))
  assert.doesNotMatch(single, /, in the billing schema"/u)
  assert.match(single, /aria-label="Table [^",]+"/u)
})

/** A card's section in `html`, from its accessible name to the end of its header. */
const header = (html, name) => {
  const at = html.indexOf(`aria-label="${name}"`)
  assert.ok(at >= 0, `no card named ${name}`)
  const start = html.indexOf('>', at) + 1
  return html.slice(start, html.indexOf('</header>', start))
}
/** The lines of a name a header draws: one for a name that fits, and a renamed card's old name, then its new one. */
const drawn = html => [...html.matchAll(/<span class="database-line">([^<]*)<\/span>/gu)].map(match => match[1])

test("a card in a namespace's box shows its name without the namespace, and keeps the whole name as its title and accessible name", async () => {
  for (const diff of [false, true]) {
    const html = await markup(commerceBefore, commerceAfter, diff)
    const products = header(html, 'Table catalog.products, in the catalog schema')
    assert.deepEqual(drawn(products), ['products'])
    assert.match(products, /title="catalog\.products"/u)
    assert.match(products, /aria-label="catalog\.products"/u)
    // The table that moved: removed from billing's box and added to catalog's, each named there without its namespace.
    assert.deepEqual(drawn(header(html, 'Table catalog.tax_rates, in the catalog schema')), ['tax_rates'])
    if (diff) assert.deepEqual(drawn(header(html, 'Table billing.tax_rates, in the billing schema')), ['tax_rates'])
    // An enum, in its namespace's box too.
    assert.deepEqual(drawn(header(html, 'Enum billing.invoice_state, in the billing schema')), ['invoice_state'])
    // The default schema's tables are in no box: named as they always were, with no title.
    const organizations = header(html, 'Table organizations')
    assert.deepEqual(drawn(organizations), ['organizations'])
    assert.doesNotMatch(organizations, /title=/u)
    // A key between two namespaces is named to assistive technology with both tables' whole names.
    assert.match(html, /aria-label="Relationship from billing\.invoice_lines\.tax_rate_id to catalog\.tax_rates\.id"/u)
  }
})

test('with one namespace there are no boxes, so a name keeps its namespace', async () => {
  const qualified = extraction =>
    inNamespace(
      {
        ...extraction,
        entities: extraction.entities.map(entity =>
          ['table', 'view', 'enum'].includes(entity.kind) ? {...entity, label: `billing.${entity.label}`} : entity,
        ),
      },
      'billing',
    )
  const html = await markup(qualified(before), qualified(after))
  const name = /aria-label="Table (billing\.[^"]+)"/u.exec(html)[1]
  // Wrapped where the card is too narrow for it, but whole.
  assert.equal(drawn(header(html, `Table ${name}`)).join(''), name)
})

/** commerce's Before with billing.tax_rates, keeping its ID, named `label` in the namespace `namespace`. */
function renamedInPlace(label, namespace) {
  return {
    ...commerceBefore,
    entities: commerceBefore.entities.map(entity =>
      entity.id === 'table:billing.tax_rates' ? {...entity, label, data: {...entity.data, namespace}} : entity,
    ),
  }
}

test("a renamed table reads old → new in its box: without the box's namespace, and with another namespace it came from", async () => {
  // Renamed within billing: neither name repeats billing.
  const within = await markup(commerceBefore, renamedInPlace('billing.vat_rates', 'billing'), true)
  const vat = header(within, 'Table billing.vat_rates, in the billing schema')
  assert.deepEqual(drawn(vat), ['tax_rates', 'vat_rates'])
  assert.match(vat, /title="billing\.vat_rates \(was billing\.tax_rates\)"/u)
  // Moved from billing to catalog with its ID: in catalog's box, its old name says it came from billing.
  const moved = await markup(commerceBefore, renamedInPlace('catalog.tax_rates', 'catalog'), true)
  const card = header(moved, 'Table catalog.tax_rates, in the catalog schema')
  assert.deepEqual(drawn(card), ['billing.tax_rates', 'tax_rates'])
  assert.match(card, /aria-label="catalog\.tax_rates \(was billing\.tax_rates\)"/u)
  // And back: in billing's box, from catalog.
  const back = await markup(renamedInPlace('catalog.tax_rates', 'catalog'), commerceBefore, true)
  assert.deepEqual(drawn(header(back, 'Table billing.tax_rates, in the billing schema')), ['catalog.tax_rates', 'tax_rates'])
})

test("a card in a namespace's box is sized for its name without the namespace, however long the namespace", async () => {
  const name = 'billing_and_subscriptions_reporting_warehouse_archive'
  const longer = extraction =>
    JSON.parse(
      JSON.stringify(extraction)
        .replaceAll('"namespace":"billing"', `"namespace":"${name}"`)
        .replaceAll(`"label":"billing.`, `"label":"${name}.`),
    )
  for (const available of [390, 1600]) {
    const frame = (await transitionOf(commerceBefore, commerceAfter, available))(1)
    const long = (await transitionOf(longer(commerceBefore), longer(commerceAfter), available))(1)
    const headers = new Map(frame.tables.map(table => [table.entity.label, table.header]))
    const billing = long.tables.filter(table => namespaceOf(table.entity) === name)
    assert.ok(billing.length > 0)
    for (const table of billing) {
      assert.equal(table.header, headers.get(table.entity.label.replace(`${name}.`, 'billing.')), `${table.entity.label} at ${available}px`)
    }
  }
})

test('a table that changes namespace in the step that drops one of its columns is named for the box it leaves, then the one it reaches', async () => {
  const country = 'column:table%3Abilling.tax_rates/country'
  const moved = movedInPlace('fulfillment')
  const dropped = {
    ...moved,
    entities: moved.entities.filter(entity => entity.id !== country),
    relationships: moved.relationships.filter(relationship => relationship.from !== country && relationship.to !== country),
  }
  for (const [a, b] of [
    [commerceBefore, dropped],
    [dropped, commerceBefore],
  ]) {
    const transition = await transitionOf(a, b, 1600)
    const id = 'table:billing.tax_rates'
    for (let index = 0; index <= 400; index++) {
      const frame = transition(index / 400)
      const card = frame.tables.find(table => table.change.id === id)
      // In transit it is in neither box (drawn on top): named for the one it leaves until the crossover, then the other.
      const {from, to, mix} = frame.stage
      const named = transition.models[showsAfter(mix) ? to : from].namespaces.get(id) ?? ''
      assert.equal(namespaceOf(card.entity), named, `at ${index / 400}`)
      if (index === 0 || index === 400) {
        const holding = frame.groups.filter(group => inside(card.box, group.box)).map(group => group.name)
        assert.deepEqual(holding, [named], `at ${index / 400}`)
      }
    }
  }
})

/** `extraction` with each card's label without its namespace, as Ecto writes them (`events`, in `analytics`). */
const unqualified = extraction => ({
  ...extraction,
  entities: extraction.entities.map(entity =>
    namespaceOf(entity) && entity.label.startsWith(`${namespaceOf(entity)}.`)
      ? {...entity, label: entity.label.slice(namespaceOf(entity).length + 1)}
      : entity,
  ),
})
/** `data` in `namespace`, or in none ('', without the field). */
function withNamespace(data, namespace) {
  const {namespace: _, ...rest} = data ?? {}
  return namespace ? {...rest, namespace} : rest
}
/** `extraction` with the card `id` in `namespace` ('' for none), its label as it was. */
const inNamespaceOf = (extraction, id, namespace) => ({
  ...extraction,
  entities: extraction.entities.map(entity => (entity.id === id ? {...entity, data: withNamespace(entity.data, namespace)} : entity)),
})

test('in the diff, a table that changes namespace with its label unchanged reads old → new, from or to the default namespace too', async () => {
  const plain = unqualified(commerceBefore)
  const [taxRates, organizations] = ['table:billing.tax_rates', 'table:organizations']
  // From billing to catalog: in catalog's box, its old name says billing.
  const across = await markup(plain, inNamespaceOf(plain, taxRates, 'catalog'), true)
  assert.deepEqual(drawn(header(across, 'Table tax_rates, in the catalog schema')), ['billing.tax_rates', 'tax_rates'])
  // From the default namespace into catalog: the new name keeps its namespace, so the two never read the same.
  const into = await markup(plain, inNamespaceOf(plain, organizations, 'catalog'), true)
  const intoCard = header(into, 'Table organizations, in the catalog schema')
  assert.deepEqual(drawn(intoCard), ['organizations', 'catalog.organizations'])
  assert.match(intoCard, /title="catalog\.organizations \(was organizations\)"/u)
  // And out of it, into no box.
  const out = await markup(inNamespaceOf(plain, organizations, 'catalog'), plain, true)
  assert.deepEqual(drawn(header(out, 'Table organizations')), ['catalog.organizations', 'organizations'])
  // A table that stays where it is reads as it always did.
  assert.deepEqual(drawn(header(across, 'Table products, in the catalog schema')), ['products'])
})

/** `extraction` without the namespace `name`'s cards, their rows and keys, and every relationship that touches them. */
function withoutNamespace(extraction, name) {
  const gone = new Set(
    extraction.entities
      .filter(entity => ['table', 'view', 'enum'].includes(entity.kind) && namespaceOf(entity) === name)
      .map(entity => entity.id),
  )
  const touches = id => [...gone].some(card => id === card || id.includes(encodeURIComponent(card)))
  return {
    ...extraction,
    entities: extraction.entities.filter(entity => !touches(entity.id) && !gone.has(entity.data?.table)),
    relationships: extraction.relationships.filter(relationship => ![relationship.id, relationship.from, relationship.to].some(touches)),
  }
}

/** A frame's boxes, top to bottom. */
const boxOrder = frame =>
  frame.groups
    .filter(group => group.opacity > 0)
    .toSorted((a, b) => a.box.y - b.box.y)
    .map(group => group.name)

test('a narrower scope keeps the namespaces in the order of every item, though its own keys would order them otherwise', async () => {
  const {transitionNamespaces} = await import('../node_modules/.cache/test/namespace-order.js')
  const all = comparisonModel(commerceBefore, commerceAfter, await engine.compare(commerceBefore, commerceAfter))
  const namespaces = transitionNamespaces(all)
  const [a, b] = [withoutNamespace(commerceBefore, 'fulfillment'), withoutNamespace(commerceAfter, 'fulfillment')]
  // Without fulfillment's keys, the narrower scope would put audit above billing.
  const own = boxOrder((await transitionOf(a, b, 1600))(1))
  assert.ok(own.indexOf('audit') < own.indexOf('billing'), own.join(','))
  for (const available of [390, 1600]) {
    const full = boxOrder((await transitionOf(commerceBefore, commerceAfter, available, {namespaces}))(1))
    const scoped = boxOrder((await transitionOf(a, b, available, {namespaces}))(1))
    assert.deepEqual(
      scoped,
      full.filter(name => scoped.includes(name)),
      `at ${available}px`,
    )
  }
})

test('switching scope to hide or reveal a whole namespace never draws a box over another, or over a card that stays it does not hold, either way', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {transitionNamespaces} = await import('../node_modules/.cache/test/namespace-order.js')
  const all = comparisonModel(commerceBefore, commerceAfter, await engine.compare(commerceBefore, commerceAfter))
  const namespaces = transitionNamespaces(all)
  for (const hidden of ['catalog', 'billing', 'fulfillment']) {
    for (const available of [390, 1600]) {
      const whole = (await transitionOf(commerceBefore, commerceAfter, available, {namespaces}))(1)
      const scoped = (
        await transitionOf(withoutNamespace(commerceBefore, hidden), withoutNamespace(commerceAfter, hidden), available, {namespaces})
      )(1)
      for (const [from, to] of [
        [whole, scoped],
        [scoped, whole],
      ]) {
        const frames = []
        for (let index = 0; index <= 400; index++) {
          const frame = morphSchemaFrame(from, to, index / 400)
          const where = `hiding ${hidden} at ${available}px, ${from === whole ? 'All to scope' : 'scope to All'}, ${index / 400}`
          frames.push([where, frame])
          // A card in transit passes over boxes and cards drawn on top (decision 0114); the cards that stay keep clear.
          const cards = frame.tables.filter(table => table.opacity > 0 && table.raised !== true)
          const boxes = frame.groups.filter(group => group.opacity > 0)
          for (const [i, one] of boxes.entries()) {
            for (const other of boxes.slice(i + 1)) {
              assert.ok(!overlaps(one.box, other.box), `${one.name}'s box over ${other.name}'s, ${where}`)
            }
            for (const card of cards.filter(table => namespaceOf(table.entity) !== one.name)) {
              assert.ok(!overlaps(one.box, card.box), `${one.name}'s box over ${card.change.id}, ${where}`)
            }
          }
        }
        assert.deepEqual(moveFailures(frames), [])
      }
    }
  }
})

test('an enum that changes namespace in the step that adds a value above its others draws every row inside it, in every frame', async () => {
  const card = 'enum:billing.invoice_state'
  // One change to the enum: it moves to fulfillment, keeping its ID, and gains a first value, so every value under it
  // is a row lower in After.
  const grown = {
    ...commerceBefore,
    entities: commerceBefore.entities.map(entity =>
      entity.id === card
        ? {...entity, data: {...entity.data, namespace: 'fulfillment', values: ['pending', ...entity.data.values]}}
        : entity,
    ),
  }
  for (const [a, b] of [
    [commerceBefore, grown],
    [grown, commerceBefore],
  ]) {
    for (const available of [390, 1600]) {
      const transition = await transitionOf(a, b, available)
      assert.equal(transition.models.length, 2, 'the move and the new value are one step')
      for (let index = 0; index <= 1000; index++) {
        const drawnCard = transition(index / 1000).tables.find(item => item.change.id === card)
        if (!drawnCard) continue
        for (const row of drawnCard.columns.filter(item => item.opacity > 0)) {
          const where = `${row.change.id} at ${available}px, ${index / 1000}`
          assert.ok(row.top + row.height <= drawnCard.box.height + 0.5, `${where}: below its card`)
        }
      }
    }
  }
})

test('in the diff, a table that moves into the only named namespace from the default one reads old → new, without boxes', async () => {
  // As Ecto writes it: every table in analytics, with labels that don't name it; one of them came from the default namespace.
  const now = inNamespace(before, 'analytics')
  const card = now.entities.find(entity => entity.kind === 'table')
  const was = inNamespaceOf(now, card.id, '')
  const html = await markup(was, now, true)
  // One namespace in the union: no boxes, so nothing else changes.
  assert.doesNotMatch(html, /, in the analytics schema"/u)
  const moved = header(html, `Table ${card.label}`)
  assert.deepEqual(drawn(moved), [card.label, `analytics.${card.label}`])
  assert.match(moved, new RegExp(`title="analytics\\.${card.label} \\(was ${card.label}\\)"`, 'u'))
  // A table that stays where it is reads as it always did.
  const other = now.entities.find(entity => entity.kind === 'table' && entity.id !== card.id)
  assert.deepEqual(drawn(header(html, `Table ${other.label}`)).join(''), other.label)
})

test("a key's accessible name gives each table's whole name in a grouped schema, though its label leaves the namespace out", async () => {
  const {linkNamer} = await import('../node_modules/.cache/test/link-names.js')
  for (const [a, b] of [
    [commerceBefore, commerceAfter],
    [unqualified(commerceBefore), unqualified(commerceAfter)],
  ]) {
    const model = comparisonModel(a, b, await engine.compare(a, b))
    const {frame} = createDatabaseDiff(model, {available: 1600})
    const name = linkNamer(frame)
    const key = frame.links.find(link => link.dependent === 'table:billing.invoice_lines' && link.principal === 'table:catalog.tax_rates')
    assert.equal(name(key), 'Relationship from billing.invoice_lines.tax_rate_id to catalog.tax_rates.id')
  }
})

test("a table that changes namespace never blinks out the keys it doesn't touch while the others close and open its gaps", async () => {
  const moved = {
    ...commerceBefore,
    entities: commerceBefore.entities.map(entity =>
      entity.id === 'table:billing.tax_rates' ? {...entity, data: {...entity.data, namespace: 'fulfillment'}} : entity,
    ),
  }
  for (const [a, b] of [
    [commerceBefore, moved],
    [moved, commerceBefore],
  ]) {
    for (const available of [390, 1600]) {
      const frameAt = await transitionOf(a, b, available)
      const steady = frameAt(0)
        .links.filter(link => ![link.dependent, link.principal].includes('table:billing.tax_rates'))
        .map(link => link.key)
      for (let index = 0; index <= 400; index++) {
        const links = new Map(frameAt(index / 400).links.map(link => [link.key, link.opacity]))
        for (const key of steady) assert.ok((links.get(key) ?? 0) >= 0.99, `${key} at ${available}px, ${index / 400}: ${links.get(key)}`)
      }
    }
  }
})
