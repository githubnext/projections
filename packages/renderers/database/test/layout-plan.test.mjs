import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {extractionModel} from '@githubnext/projections-renderer-kit'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {layoutPlan, stackGutter} from '../node_modules/.cache/test/layout-plan.js'
import {createDatabaseDiff} from '../node_modules/.cache/test/diff.js'
import {schemaMetrics} from '../node_modules/.cache/test/schema.js'
import {wrappedAspect} from '../node_modules/.cache/test/wrapped-ranks.js'

const demand = (ranks, lanes) => ({ranks, need: 0, lanes: () => lanes})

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
  // Without links, a stack has no gutter.
  assert.equal(layoutPlan(1280, demand(7, 0)).mode, 'stack')
})

test('a large schema wraps into a grid of a stage’s proportions, every link still running between columns', () => {
  const schema = JSON.parse(readFileSync(new URL('../fixtures/large-schema.json', import.meta.url), 'utf8'))
  for (const available of [1280, 390]) {
    const {frame, layout} = createDatabaseDiff(extractionModel(schema), {available})
    assert.equal(layout.mode, 'columns', `${available}`)
    const aspect = layout.width / layout.height
    // Within a factor of the aim either way: crossing links' slots make the columns a little taller than wrapped.
    assert.ok(aspect > wrappedAspect / 2 && aspect < wrappedAspect * 2, `${available}: ${layout.width} × ${layout.height}`)
    // Ranks keep their order: a principal is never in a column right of its dependents, unless the link runs back.
    const x = new Map([...layout.tables].map(([id, box]) => [id, box.x]))
    const forward = frame.links.filter(link => x.get(link.principal) < x.get(link.dependent))
    assert.ok(forward.length / frame.links.length > 0.9)
    // No two cards overlap.
    const boxes = [...layout.tables.values()]
    for (const [index, a] of boxes.entries()) {
      for (const b of boxes.slice(index + 1)) {
        assert.ok(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y)
      }
    }
  }
})
