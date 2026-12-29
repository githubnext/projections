import {test} from 'node:test'
import assert from 'node:assert/strict'

// A scope switch between two layouts of a schema: what only one draws fades with the move rather than going or coming in
// one frame.

const column = {change: {id: 'orders.id'}, kind: 'column', top: 30, height: 20, opacity: 1}
const frame = () => ({
  mode: 'compact',
  width: 300,
  height: 200,
  tables: [{change: {id: 'orders'}, box: {x: 0, y: 0, width: 200, height: 80}, header: 30, status: 0, opacity: 1, columns: [column]}],
  links: [],
  tags: [],
  stage: {from: 0, to: 0, mix: 0},
})

test('a row only the old layout has fades out where it was as its card shrinks, not at once as the edge passes it', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const row = (id, top) => ({change: {id}, kind: 'key', top, height: 32, opacity: 1})
  const card = (height, rows) => ({...frame().tables[0], box: {x: 0, y: 0, width: 200, height}, columns: rows})
  const from = {...frame(), tables: [card(400, [row('kept', 30), row('index', 360)])]}
  const to = {...frame(), tables: [card(100, [row('kept', 30)])]}
  // A tenth of the way the card would have crossed the leaving row; it is still mostly drawn, fading, and the card,
  // which clips what it holds, still holds it.
  const tenth = morphSchemaFrame(from, to, 0.1).tables[0]
  const leaving = tenth.columns.find(item => item.change.id === 'index')
  assert.ok(leaving.opacity > 0.5 && leaving.opacity < 1, `opacity ${leaving.opacity}`)
  assert.ok(tenth.box.height > 360 + 32 * leaving.opacity - 1, `card ${tenth.box.height}`)
  // A move that starts from this one mid-way (another fold changing) starts at the card's height as drawn.
  const midway = morphSchemaFrame(from, to, 0.3)
  const again = morphSchemaFrame(midway, to, 0).tables[0].box.height
  assert.ok(Math.abs(again - midway.tables[0].box.height) < 1e-9, `restarts at ${again}, not ${midway.tables[0].box.height}`)
  // The card closes in step: never taller than it was, on its way to its new height as the row goes.
  let last = 400
  for (let step = 1; step <= 20; step++) {
    const {height} = morphSchemaFrame(from, to, step / 20).tables[0].box
    assert.ok(height <= last + 1e-9, `grows at ${step / 20}`)
    last = height
  }
})

test('a tag only one frame draws fades in or out, and the move says which tags each draws', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const tag = id => ({change: {id}, opacity: 1, label: {from: id, to: id, mix: 0}})
  const from = {...frame(), tags: [tag('pgcrypto'), tag('citext')]}
  const to = {...frame(), tags: [tag('citext'), tag('uuid')]}
  const at = mix => {
    const drawn = morphSchemaFrame(from, to, mix)
    return {frame: drawn, opacity: id => drawn.tags.find(item => item.change.id === id)?.opacity}
  }
  // The leaving tag fades out first, before any slot moves; the kept one moves; the arriving one fades in last.
  const leaving = at(0.1)
  assert.ok(leaving.opacity('pgcrypto') > 0 && leaving.opacity('pgcrypto') < 1, 'fading out')
  assert.equal(leaving.opacity('citext'), 1)
  assert.equal(leaving.opacity('uuid'), 0)
  assert.deepEqual(leaving.frame.tagMove, {origin: from, to: ['citext', 'uuid'], mix: 0})
  const moving = at(0.5)
  assert.equal(moving.opacity('pgcrypto'), 0, 'gone before the slots move')
  assert.equal(moving.opacity('uuid'), 0, 'arrives only once the slots have moved')
  assert.ok(moving.frame.tagMove.mix > 0 && moving.frame.tagMove.mix < 1)
  const arriving = at(0.9)
  assert.ok(arriving.opacity('uuid') > 0 && arriving.opacity('uuid') < 1, 'fading in')
  assert.equal(arriving.frame.tagMove.mix, 1)
  assert.equal(morphSchemaFrame(from, to, 1).tagMove, undefined, 'landed')
})

test("a tag's slot moves from one wrap to the other; one only either wrap places stays in its slot", async () => {
  const {movedTags, wrapTags} = await import('../node_modules/.cache/test/tag-wrap.js')
  const sizes = {widths: [100, 100, 100], height: 20, columnGap: 10, rowGap: 5}
  const tags = [{id: 'a'}, {id: 'b'}, {id: 'c'}]
  const was = wrapTags(tags, sizes, 400, 'a\u0000b\u0000c')
  const now = wrapTags(tags, sizes, 400, 'b\u0000c')
  const half = movedTags(was, now, 0.5)
  for (const id of ['b', 'c']) assert.equal(half.slots.get(id).x, (was.slots.get(id).x + now.slots.get(id).x) / 2)
  assert.deepEqual(half.slots.get('a'), was.slots.get('a'), 'the leaving tag fades where it was')
  assert.deepEqual(movedTags(was, now, 1).slots.get('b'), now.slots.get('b'))
})

test("a link's shaft runs into its arrowhead in one straight piece, however short a stub its last turn leaves", async () => {
  const {linkPath} = await import('../node_modules/.cache/test/link-geometry.js')
  // database/expression-index's foreign key as switching to All moves its row from 54 to 86: partway, the S's shallow
  // turns stop a unit or two short of the lead-in, a stub that drawn on its own reads as part of the turn.
  const pieces = []
  for (let step = 0; step <= 320; step++) {
    const y = 54 + step / 10
    const link = {
      points: [
        {x: 506, y},
        {x: 440, y: 54},
      ],
      sides: ['left', 'right'],
      shape: 'curved',
      tracks: [0],
    }
    const numbers = linkPath(link)
      .match(/-?\d+(\.\d+)?/gu)
      .map(Number)
    const points = []
    for (let index = 0; index + 1 < numbers.length; index += 2) points.push({x: numbers[index], y: numbers[index + 1]})
    // Cubics after the move to the first point, by their four points; those straight along the arrowhead's line.
    const straight = []
    for (let index = 0; index + 3 < points.length; index += 3) straight.push(points.slice(index, index + 4).every(point => point.y === 54))
    const last = straight.lastIndexOf(false)
    if (y > 54 && straight.length - 1 - last !== 1) pieces.push(`y ${y}: ${straight.length - 1 - last}`)
  }
  assert.deepEqual(pieces, [])
})

test('a card whose move would pass through another glides over it on top, however fast it moves past it', async () => {
  const {moveFailures} = await import('./stacking.mjs')
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const card = (id, y) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x: 0, y, width: 200, height: 71},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  const layout = cards => ({
    mode: 'stack',
    width: 300,
    height: 3400,
    tables: cards,
    links: [],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  // `fast` crosses `still` within the first thirty-second of its move: between any samples sixteen to a move would take.
  const [from, to] = [layout([card('fast', 0), card('still', 100)]), layout([card('fast', 3200), card('still', 100)])]
  for (const [a, b] of [
    [from, to],
    [to, from],
  ]) {
    const frames = []
    for (let index = 0; index <= 4000; index++) {
      const drawn = morphSchemaFrame(a, b, index / 4000)
      frames.push([String(index / 4000), drawn])
      // Drawn whole throughout, raised over `still` for the move: it travels, never fading out and back in.
      const fast = drawn.tables.find(table => table.change.id === 'fast')
      assert.equal(fast?.opacity, 1, `fast drawn whole at ${index / 4000}`)
      if (index < 4000) assert.equal(fast.raised, true, `fast on top at ${index / 4000}`)
    }
    // Sampled finely enough to see it cross `still` (decision 0114): over it only on top, while it moves.
    assert.ok(
      frames.some(([, drawn]) => {
        const [one, other] = drawn.tables
        return one.box.y < other.box.y + other.box.height && other.box.y < one.box.y + one.box.height
      }),
      'crosses still',
    )
    assert.deepEqual(moveFailures(frames), [])
  }
})

// A switch between Changes and All on a real schema: sql-commerce's Changes scope, narrowed as the shell narrows it.
async function commerceScopes(available, diff) {
  const {readFileSync} = await import('node:fs')
  const {changesScope, comparisonModel, scheduleSteps, scopedModel} = await import('@githubnext/projections-renderer-kit')
  const {createNativeEngine} = await import('@githubnext/projections-engine/native')
  const {createDatabaseTransition} = await import('../node_modules/.cache/test/transition.js')
  const {createDatabaseDiff} = await import('../node_modules/.cache/test/diff.js')
  const {databaseContext} = await import('../node_modules/.cache/test/scope.js')
  const {scopeNamespaces, scopePlan} = await import('../node_modules/.cache/test/namespace-order.js')
  const fixture = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  const [a, b] = [fixture('sql-commerce-before'), fixture('sql-commerce-after')]
  const all = comparisonModel(a, b, await createNativeEngine().compare(a, b))
  const scope = changesScope(all, {query: '', changesOnly: true, ids: null})
  const narrowed = scopedModel(all, new Set([...scope.shown, ...databaseContext(all, scope.changes)]), 'fold').model
  const namespaces = scopeNamespaces(all, diff)
  const plan = scopePlan(all, diff, {available, namespaces})
  // All is drawn with no scope, so with its own order and plan, as the view draws it; Changes with every item's.
  const frameOf = (model, options) =>
    diff
      ? createDatabaseDiff(model, {available, ...options}).frame
      : createDatabaseTransition(model, scheduleSteps(model), {available, ...options})(1)
  return {whole: frameOf(all, {}), scoped: frameOf(narrowed, {namespaces, plan})}
}

const scopeCases = [390, 1600].flatMap(available =>
  [false, true].map(diff => ({available, diff, name: `${available}px ${diff ? 'diff' : 'animated'}`})),
)

test('switching scope draws each link only against where its own cards are: never strayed from both its ends', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {linkRoute} = await import('../node_modules/.cache/test/link-geometry.js')
  // How far a link's drawn route (its spline's control points, which hold the curve) strays outside its two cards' union.
  const stray = (link, drawn) => {
    const cards = [link.dependent, link.principal].map(id => drawn.tables.find(table => table.change.id === id && table.opacity > 0))
    if (cards.some(card => !card)) return undefined
    const [one, other] = cards.map(card => card.box)
    const route = linkRoute(link)
    return Math.max(
      Math.min(one.x, other.x) - Math.min(...route.map(point => point.x)),
      Math.max(...route.map(point => point.x)) - Math.max(one.x + one.width, other.x + other.width),
      Math.min(one.y, other.y) - Math.min(...route.map(point => point.y)),
      Math.max(...route.map(point => point.y)) - Math.max(one.y + one.height, other.y + other.height),
      0,
    )
  }
  for (const {available, diff, name} of scopeCases) {
    const {whole, scoped} = await commerceScopes(available, diff)
    for (const [from, to, way] of [
      [scoped, whole, 'Changes to All'],
      [whole, scoped, 'All to Changes'],
    ]) {
      // The routing margin: the most the link strays in either scope as the router drew it there.
      const margin = new Map()
      for (const drawn of [from, to]) {
        for (const link of drawn.links) margin.set(link.relationship, Math.max(margin.get(link.relationship) ?? 0, stray(link, drawn) ?? 0))
      }
      for (let index = 0; index <= 200; index++) {
        const drawn = morphSchemaFrame(from, to, index / 200)
        for (const link of drawn.links.filter(item => item.opacity > 0.01)) {
          const where = `${link.dependent} → ${link.principal}, ${way} at ${name}, ${index / 200}`
          const strays = stray(link, drawn)
          assert.notEqual(strays, undefined, `drawn without both its cards: ${where}`)
          assert.ok(strays <= margin.get(link.relationship) + 1, `strays ${Math.round(strays)}px past its cards: ${where}`)
        }
      }
    }
  }
})

test('every scope lays a card out as wide, so switching scope moves cards and never resizes one', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  for (const {available, diff, name} of scopeCases) {
    const {whole, scoped} = await commerceScopes(available, diff)
    const widths = new Map(whole.tables.map(table => [table.change.id, table.box.width]))
    const shared = scoped.tables.filter(table => widths.has(table.change.id))
    assert.ok(shared.length > 0, name)
    for (const table of shared) assert.equal(table.box.width, widths.get(table.change.id), `${table.change.id} at ${name}`)
    for (const [from, to] of [
      [scoped, whole],
      [whole, scoped],
    ]) {
      for (let index = 0; index <= 100; index++) {
        for (const table of morphSchemaFrame(from, to, index / 100).tables.filter(item => item.opacity > 0)) {
          assert.equal(table.box.width, widths.get(table.change.id) ?? table.box.width, `${table.change.id} at ${name}, ${index / 100}`)
        }
      }
    }
  }
})

test('switching scope never draws a link through a card, and keeps one drawn whole while its morph stays clear', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {linkRoute} = await import('../node_modules/.cache/test/link-geometry.js')
  const {sampleSpline} = await import('@githubnext/projections-renderer-kit')
  const inside = (point, box) =>
    point.x > box.x + 1 && point.x < box.x + box.width - 1 && point.y > box.y + 1 && point.y < box.y + box.height - 1
  let whole = 0
  for (const {available, diff, name} of scopeCases) {
    const {whole: all, scoped} = await commerceScopes(available, diff)
    for (const [from, to, way] of [
      [scoped, all, 'Changes to All'],
      [all, scoped, 'All to Changes'],
    ]) {
      const drawnAt = new Map()
      for (let index = 0; index <= 200; index++) {
        const drawn = morphSchemaFrame(from, to, index / 200)
        for (const link of drawn.links.filter(item => item.opacity > 0.01)) {
          const crossed = drawn.tables.find(
            card =>
              card.opacity >= 0.05 &&
              card.change.id !== link.dependent &&
              card.change.id !== link.principal &&
              sampleSpline(linkRoute(link)).some(point => inside(point, card.box)),
          )
          assert.equal(crossed, undefined, `${link.relationship} through ${crossed?.change.id}, ${way} at ${name}, ${index / 200}`)
          drawnAt.set(link.relationship, Math.min(drawnAt.get(link.relationship) ?? 1, link.opacity))
        }
      }
      // Most links both scopes draw stay whole through the switch: only one that would cross a card is redrawn.
      whole += [...drawnAt.values()].filter(opacity => opacity >= 0.99).length
    }
  }
  assert.ok(whole > 0)
})

test("a link whose routes cross ranks the other's doesn't, at both ends, hands one over to the other, drawn whole throughout", async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const card = (id, x) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x, y: 0, width: 200, height: 120},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  const link = points => ({
    key: 'orders → customers',
    relationship: 'orders → customers',
    dependent: 'orders',
    principal: 'customers',
    type: 'many-to-one',
    shape: 'curved',
    points,
    sides: ['right', 'left'],
    tracks: Array.from({length: points.length / 2}, () => 0),
    opacity: 1,
    status: 'unchanged',
  })
  const layout = route => ({
    mode: 'columns',
    width: 1100,
    height: 400,
    tables: [card('orders', 0), card('customers', 900)],
    links: [link([{x: 200, y: 60}, ...route, {x: 900, y: 60}])],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  // The old route crosses the rank at 300; the new one those at 500 and 750: neither is a run of the other's.
  const [from, to] = [
    layout([
      {x: 300, y: 200},
      {x: 400, y: 200},
    ]),
    layout([
      {x: 500, y: 300},
      {x: 600, y: 300},
      {x: 750, y: 250},
      {x: 850, y: 250},
    ]),
  ]
  for (const [a, b] of [
    [from, to],
    [to, from],
  ]) {
    for (let index = 0; index <= 100; index++) {
      const [drawn] = morphSchemaFrame(a, b, index / 100).links
      assert.ok(drawn && drawn.opacity >= 0.99, `drawn whole at ${index / 100}`)
      for (const point of drawn.points) {
        assert.ok(point.x >= 200 && point.x <= 900 && point.y >= 60 && point.y <= 300, `${point.x},${point.y} at ${index / 100}`)
      }
    }
    assert.deepEqual(morphSchemaFrame(a, b, 0).links[0].points, a.links[0].points)
  }
})

test('a link drawn alike in both frames is redrawn, not moved, when its waypoints would pass through a card between them', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {linkRoute} = await import('../node_modules/.cache/test/link-geometry.js')
  const {sampleSpline} = await import('@githubnext/projections-renderer-kit')
  const card = (id, x, y, height) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x, y, width: 200, height},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  // Over the card between its two ends in one frame (y 138), under it in the other (y 282): halfway is through it.
  const layout = y => ({
    mode: 'columns',
    width: 1100,
    height: 400,
    tables: [card('orders', 0, 100, 160), card('blocker', 400, 150, 120), card('customers', 900, 100, 160)],
    links: [
      {
        key: 'orders → customers',
        relationship: 'orders → customers',
        dependent: 'orders',
        principal: 'customers',
        type: 'many-to-one',
        shape: 'curved',
        points: [
          {x: 200, y: 180},
          {x: 300, y},
          {x: 700, y},
          {x: 900, y: 180},
        ],
        sides: ['right', 'left'],
        tracks: [0, 0],
        opacity: 1,
        status: 'unchanged',
      },
    ],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  const blocker = {x: 400, y: 150, width: 200, height: 120}
  const inside = point => point.x > 401 && point.x < 599 && point.y > 151 && point.y < 269
  for (const [a, b] of [
    [layout(138), layout(282)],
    [layout(282), layout(138)],
  ]) {
    for (let index = 0; index <= 200; index++) {
      const [link] = morphSchemaFrame(a, b, index / 200).links
      if (!link || link.opacity <= 0.01) continue
      assert.ok(
        !sampleSpline(linkRoute(link)).some(inside),
        `through the card at ${blocker.y}–${blocker.y + blocker.height}, ${index / 200}`,
      )
    }
  }
})

test('a switch taken back mid-move never draws a card outside its namespace box', async () => {
  const {morphSchemaFrame, morphPhases} = await import('../node_modules/.cache/test/morph.js')
  const namespace = entity => entity?.data?.namespace ?? ''
  const within = (box, outer) =>
    box.x >= outer.x - 1 &&
    box.y >= outer.y - 1 &&
    box.x + box.width <= outer.x + outer.width + 1 &&
    box.y + box.height <= outer.y + outer.height + 1
  for (const {available, diff, name} of scopeCases) {
    const {whole, scoped} = await commerceScopes(available, diff)
    for (const [from, to, way] of [
      [whole, scoped, 'All to Changes and back'],
      [scoped, whole, 'Changes to All and back'],
    ]) {
      // Halfway through the cards' move: what leaves is gone, held at no opacity, and what arrives hasn't come.
      const phases = morphPhases(from, to)
      const halfway = (phases.leave + phases.move / 2) / (phases.leave + phases.move + phases.arrive)
      const interrupted = morphSchemaFrame(from, to, halfway)
      for (let index = 0; index <= 200; index++) {
        const drawn = morphSchemaFrame(interrupted, from, index / 200)
        const boxes = (drawn.groups ?? []).filter(group => group.opacity > 0)
        if (!boxes.length) continue
        for (const card of drawn.tables.filter(table => table.opacity > 0.01 && namespace(table.entity))) {
          const home = boxes.find(group => group.name === namespace(card.entity))
          assert.ok(home && within(card.box, home.box), `${card.change.id} outside its box, ${way} at ${name}, ${index / 200}`)
        }
      }
    }
  }
})

test('a link that stays where it is is redrawn when a card moves across it, and stays drawn when one only passes near', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {linkRoute} = await import('../node_modules/.cache/test/link-geometry.js')
  const {sampleSpline} = await import('@githubnext/projections-renderer-kit')
  const card = (id, x, y, height) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x, y, width: 200, height},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  // The link runs straight along y 180 in both frames; the card between its ends moves from `above` to `below`.
  const layout = y => ({
    mode: 'columns',
    width: 1100,
    height: 400,
    tables: [card('orders', 0, 100, 160), card('mover', 400, y, 60), card('customers', 900, 100, 160)],
    links: [
      {
        key: 'orders → customers',
        relationship: 'orders → customers',
        dependent: 'orders',
        principal: 'customers',
        type: 'many-to-one',
        shape: 'curved',
        points: [
          {x: 200, y: 180},
          {x: 300, y: 180},
          {x: 700, y: 180},
          {x: 900, y: 180},
        ],
        sides: ['right', 'left'],
        tracks: [0, 0],
        opacity: 1,
        status: 'unchanged',
      },
    ],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  const crossings = (above, below) => {
    const met = []
    for (const [a, b] of [
      [layout(above), layout(below)],
      [layout(below), layout(above)],
    ]) {
      for (let index = 0; index <= 200; index++) {
        const drawn = morphSchemaFrame(a, b, index / 200)
        const [link] = drawn.links
        const mover = drawn.tables.find(table => table.change.id === 'mover')
        if (!link || link.opacity <= 0.01 || !mover || mover.opacity <= 0.01) continue
        const {x, y, width, height} = mover.box
        const inside = point => point.x > x + 1 && point.x < x + width - 1 && point.y > y + 1 && point.y < y + height - 1
        if (sampleSpline(linkRoute(link)).some(inside)) met.push(index / 200)
      }
    }
    return met
  }
  assert.deepEqual(crossings(40, 260), [], 'drawn through the card moving across it')
  // A card that moves without reaching it leaves it drawn, whole, throughout.
  for (let index = 0; index <= 200; index++) {
    const [link] = morphSchemaFrame(layout(0), layout(40), index / 200).links
    assert.equal(link?.opacity, 1, `faded though nothing crosses it, ${index / 200}`)
  }
})

test('a switch taken back mid-move moves its tags from the frame as it was drawn, by which their layout is kept', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const tag = (id, opacity = 1) => ({change: {id}, opacity, label: {from: id, to: id, mix: 0}})
  // Interrupted after its leaving tag faded out: still in the frame, at no opacity.
  const given = {...frame(), tags: [tag('pgcrypto', 0), tag('citext')]}
  const to = {...frame(), tags: [tag('citext'), tag('uuid')]}
  for (const mix of [0, 0.3, 0.6, 0.9]) assert.equal(morphSchemaFrame(given, to, mix).tagMove.origin, given, `at ${mix}`)
})

test("a row's key marker only one view draws fades with the switch, never appearing or going in one frame", async () => {
  const {morphSchemaFrame, morphPhases} = await import('../node_modules/.cache/test/morph.js')
  const marker = {key: 'constraint:orders/fk', label: 'FK', title: 'Foreign key'}
  const plain = frame()
  const marked = {...frame(), tables: [{...frame().tables[0], columns: [{...column, marker}]}]}
  for (const [from, to, way] of [
    [plain, marked, 'appears'],
    [marked, plain, 'goes'],
  ]) {
    const phases = morphPhases(from, to)
    assert.ok(way === 'appears' ? phases.arrive > 0 : phases.leave > 0, `${way}: the switch fades it`)
    const total = phases.leave + phases.move + phases.arrive
    const at = ms => morphSchemaFrame(from, to, ms / total).tables[0].columns[0]
    const shown = ms => {
      const row = at(ms)
      return row.marker ? (row.markerOpacity ?? 1) : 0
    }
    if (way === 'appears') {
      assert.equal(shown(phases.leave + phases.move / 2), 0, 'not drawn while the cards move')
      const arriving = shown(phases.leave + phases.move + phases.arrive / 2)
      assert.ok(arriving > 0 && arriving < 1, `fading in as the switch arrives: ${arriving}`)
    } else {
      const leaving = shown(phases.leave / 2)
      assert.ok(leaving > 0 && leaving < 1, `fading out as the switch leaves: ${leaving}`)
      assert.equal(shown(phases.leave + phases.move / 2), 0, 'gone while the cards move')
    }
  }
})

test("a bracket is checked for clearance where it's drawn: one a card moves across is redrawn, not drawn through it", async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {linkRoute} = await import('../node_modules/.cache/test/link-geometry.js')
  const {sampleSpline} = await import('@githubnext/projections-renderer-kit')
  const card = (id, x, y, width, height) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x, y, width, height},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  // orders and customers in one column, the key between them a bracket out right of them, its upright drawn at x 260
  // (its gap's track): `drawnRoute` would put it at 234.5 again. `mover` slides down across x 250 to 270.
  const layout = y => ({
    mode: 'columns',
    width: 600,
    height: 600,
    tables: [card('orders', 0, 0, 200, 80), card('customers', 0, 200, 200, 80), card('mover', 250, y, 20, 40)],
    links: [
      {
        key: 'orders → customers',
        relationship: 'orders → customers',
        dependent: 'orders',
        principal: 'customers',
        type: 'many-to-one',
        shape: 'orthogonal',
        points: [
          {x: 200, y: 40},
          {x: 260, y: 40},
          {x: 260, y: 240},
          {x: 200, y: 240},
        ],
        sides: ['right', 'right'],
        tracks: [0],
        opacity: 1,
        status: 'unchanged',
      },
    ],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  for (const [a, b] of [
    [layout(-100), layout(400)],
    [layout(400), layout(-100)],
  ]) {
    for (let index = 0; index <= 400; index++) {
      const drawn = morphSchemaFrame(a, b, index / 400)
      const [link] = drawn.links
      const mover = drawn.tables.find(table => table.change.id === 'mover')
      if (!link || link.opacity <= 0.01 || !mover) continue
      const {x, y, width, height} = mover.box
      const inside = point => point.x > x + 1 && point.x < x + width - 1 && point.y > y + 1 && point.y < y + height - 1
      assert.ok(!sampleSpline(linkRoute(link)).some(inside), `drawn through mover at ${index / 400}`)
    }
  }
})

test('a switch taken back mid-move keeps the card it drew on top there, so two cards never change places on top', async () => {
  const {morphSchemaFrame} = await import('../node_modules/.cache/test/morph.js')
  const {moveFailures} = await import('./stacking.mjs')
  const card = (id, y) => ({
    change: {id},
    entity: {id, kind: 'table', label: id},
    box: {x: 0, y, width: 200, height: 60},
    header: 30,
    status: 0,
    opacity: 1,
    columns: [],
  })
  const layout = (a, b, c) => ({
    mode: 'stack',
    width: 300,
    height: 600,
    tables: [card('a', a), card('b', b), card('c', c)],
    links: [],
    tags: [],
    groups: [],
    stage: {from: 0, to: 0, mix: 0},
  })
  // a crosses b and c on its way down, so it is drawn on top; taken back halfway, while a and b overlap.
  const [from, to] = [layout(0, 200, 400), layout(200, 0, 100)]
  // Taken back where a and b are nearest, overlapping.
  const gap = mix => {
    const [one, other] = morphSchemaFrame(from, to, mix).tables
    return Math.abs(one.box.y - other.box.y)
  }
  const back = Array.from({length: 1001}, (_, index) => index / 1000).reduce((best, mix) => (gap(mix) < gap(best) ? mix : best))
  const frames = []
  for (let index = 0; index <= 100; index++) frames.push([`there ${index / 100}`, morphSchemaFrame(from, to, (back * index) / 100)])
  const interrupted = frames.at(-1)[1]
  const [a, b] = interrupted.tables
  assert.ok(Math.abs(a.box.y - b.box.y) < 60, 'a and b overlap where it is taken back')
  assert.equal(a.raised, true)
  for (let index = 1; index <= 100; index++) frames.push([`back ${index / 100}`, morphSchemaFrame(interrupted, from, index / 100)])
  assert.deepEqual(moveFailures(frames), [])
})

test('a switch taken back mid-fade starts a key marker from how present it was drawn, in either fade', async () => {
  const {morphSchemaFrame, morphPhases} = await import('../node_modules/.cache/test/morph.js')
  const marker = {key: 'constraint:orders/fk', label: 'FK', title: 'Foreign key'}
  const plain = frame()
  const marked = {...frame(), tables: [{...frame().tables[0], columns: [{...column, marker}]}]}
  const shown = drawn => {
    const row = drawn.tables[0].columns[0]
    return row.marker ? (row.markerOpacity ?? 1) : 0
  }
  // Halfway through the marker's fade: out as the switch leaves, or in as it arrives.
  for (const [from, to, fade] of [
    [marked, plain, 'out'],
    [plain, marked, 'in'],
  ]) {
    const phases = morphPhases(from, to)
    const total = phases.leave + phases.move + phases.arrive
    const at = fade === 'out' ? phases.leave / 2 : phases.leave + phases.move + phases.arrive / 2
    const interrupted = morphSchemaFrame(from, to, at / total)
    const drawn = shown(interrupted)
    assert.ok(drawn > 0.1 && drawn < 0.9, `fading ${fade}: ${drawn}`)
    // Back to where it came from, and on to the other view: no frame of either starts it whole or gone.
    for (const next of [from, to]) {
      const first = shown(morphSchemaFrame(interrupted, next, 0))
      assert.ok(
        Math.abs(first - drawn) < 0.05,
        `fading ${fade}, then toward ${next === marked ? 'marked' : 'plain'}: ${first} after ${drawn}`,
      )
    }
  }
})
