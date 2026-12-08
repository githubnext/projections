import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {comparisonModel, extractionModel, scheduleSteps} from '@githubnext/projections-renderer-kit'
import {createNativeEngine} from '@githubnext/projections-engine/native'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {layoutPlan, stackGutter, wrappedRoom} from '../node_modules/.cache/test/layout-plan.js'
import {defaultChrome} from '../node_modules/.cache/test/text.js'
import {openingFloorPx} from '@githubnext/projections-renderer-sdk/presentation'
import {createDatabaseDiff} from '../node_modules/.cache/test/diff.js'
import {createDatabaseTransition} from '../node_modules/.cache/test/transition.js'
import {schemaMetrics} from '../node_modules/.cache/test/schema.js'
import {wrappedAspect} from '../node_modules/.cache/test/wrapped-ranks.js'

const floor = openingFloorPx / defaultChrome.smallestText
const demand = (ranks, lanes) => ({ranks, need: 0, lanes: () => lanes, floor})

test('the layout plan: ranked columns where the ranks fit, a stack while its lanes are no wider than its cards, else wrapped ranks', () => {
  assert.equal(layoutPlan(1280, demand(4, 30)).mode, 'columns')
  // Seven ranks don't fit a desktop frame: a stack with a modest gutter serves, read by scrolling.
  const stacked = layoutPlan(1280, demand(7, 10))
  assert.equal(stacked.mode, 'stack')
  assert.equal(stacked.gutter, stackGutter(10))
  // A gutter a little wider than a phone still leaves a stack about its cards.
  assert.equal(layoutPlan(260, demand(3, 8)).mode, 'stack')
  // A hundred lanes would leave the cards a sliver beside a drawing of lines.
  const wrapped = layoutPlan(1280, demand(7, 100))
  assert.equal(wrapped.mode, 'wrapped')
  assert.ok(wrapped.cardWidth >= schemaMetrics.maxCard)
  // Opened at the floor, a wrapped grid that wide fills the frame across, and no more.
  assert.equal(wrapped.room, wrappedRoom(1280, floor))
  assert.ok(wrapped.room * floor <= 1280 && (wrapped.room + 1) * floor > 1280)
  // A frame where text needs no floor: its own width.
  assert.equal(wrappedRoom(588, 0), 588)
  // Without links, a stack has no gutter.
  assert.equal(layoutPlan(1280, demand(7, 0)).mode, 'stack')
})

const read = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
const overlapping = boxes => {
  for (const [index, a] of boxes.entries()) {
    for (const b of boxes.slice(index + 1)) {
      if (!(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y)) return [a, b]
    }
  }
  return undefined
}

/** Whether a straight segment from `a` to `b` passes through a box's inside (its border's width in from each edge). */
const crosses = (a, b, box) => {
  const inset = 1
  const [left, right, top, bottom] = [box.x + inset, box.x + box.width - inset, box.y + inset, box.y + box.height - inset]
  const steps = Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 4)
  for (let step = 0; step <= steps; step++) {
    const x = a.x + ((b.x - a.x) * step) / Math.max(1, steps),
      y = a.y + ((b.y - a.y) * step) / Math.max(1, steps)
    if (x > left && x < right && y > top && y < bottom) return true
  }
  return false
}

test('a large schema wraps into a grid of a stage’s proportions where the frame has room, every link still running between columns', () => {
  const schema = JSON.parse(readFileSync(new URL('../fixtures/large-schema.json', import.meta.url), 'utf8'))
  for (const available of [1280, 588, 390]) {
    const {frame, layout} = createDatabaseDiff(extractionModel(schema), {available})
    assert.equal(layout.mode, 'columns', `${available}`)
    // Opened at the floor, the grid is no wider than the frame: it scrolls down, never sideways.
    assert.ok(layout.width <= wrappedRoom(available, floor), `${available}: ${layout.width} wide`)
    const aspect = layout.width / layout.height
    // Where the frame has room, within a factor of the aim either way: crossing links' slots make the columns a little
    // taller than wrapped. Narrower, as wide as it may be: another column would overflow.
    const narrowed = layout.width + schemaMetrics.rankGap + layout.cardWidth > wrappedRoom(available, floor)
    if (!narrowed) assert.ok(aspect > wrappedAspect / 2 && aspect < wrappedAspect * 2, `${available}: ${layout.width} × ${layout.height}`)
    // Ranks keep their order: a principal is never in a column right of its dependents, unless the link runs back.
    const x = new Map([...layout.tables].map(([id, box]) => [id, box.x]))
    const forward = frame.links.filter(link => x.get(link.principal) < x.get(link.dependent))
    assert.ok(forward.length / frame.links.length > 0.9)
    assert.equal(overlapping([...layout.tables.values()]), undefined)
    // A link crossing a column passes above all of its cards (the crossing band), never between two.
    const boxes = [...layout.tables.values()]
    for (const [key, route] of layout.routes) {
      for (const point of route) {
        const column = boxes.filter(box => box.x === point.x || box.x + box.width === point.x)
        assert.ok(column.length === 0 || point.y < Math.min(...column.map(box => box.y)), `${key} at ${point.x}, ${point.y}`)
      }
    }
  }
})

test('a wrapped schema animates in one frame: every stage wraps, cards keep their columns and never overlap, and the frame never resizes', async () => {
  // Three tables arrive and one leaves with the foreign keys to it, while the schema stays too large to stack.
  const engine = createNativeEngine()
  for (const [a, b] of [
    [read('large-schema'), read('large-schema-after')],
    [read('large-schema-after'), read('large-schema')],
  ]) {
    const model = comparisonModel(a, b, await engine.compare(a, b))
    for (const available of [1280, 390]) {
      const transition = createDatabaseTransition(model, scheduleSteps(model), {available})
      assert.ok(transition.layouts.length > 1)
      for (const layout of transition.layouts) assert.equal(layout.mode, 'columns')
      // No card changes column between stages: a column a stage leaves empty stays, so nothing slides sideways.
      const column = new Map()
      for (const layout of transition.layouts) {
        for (const [id, box] of layout.tables) {
          assert.equal(column.get(id) ?? box.x, box.x, id)
          column.set(id, box.x)
        }
      }
      const first = transition(0)
      for (let index = 0; index <= 100; index++) {
        const frame = transition(index / 100)
        assert.equal(frame.width, first.width)
        assert.equal(frame.height, first.height)
        const visible = frame.tables.filter(table => table.opacity > 0.01)
        assert.equal(overlapping(visible.map(table => table.box)), undefined, `${available} px at ${index / 100}`)
        // No visible link runs through a visible card other than its own two.
        for (const link of frame.links.filter(item => item.opacity > 0.01)) {
          for (const table of visible) {
            if (table.change.id === link.dependent || table.change.id === link.principal) continue
            const crossing = link.points.slice(1).some((point, at) => crosses(link.points[at], point, table.box))
            assert.equal(crossing, false, `${link.key} through ${table.change.id} at ${index / 100}, ${available} px`)
          }
        }
      }
    }
  }
})
