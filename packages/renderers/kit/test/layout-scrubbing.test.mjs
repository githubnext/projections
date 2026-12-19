// The layout checks that scrub every scenario's transition frame by frame, apart from layout.test.mjs so the test runner
// runs them beside its other files rather than after its other tests.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, createGraphTransition, sampleSpline, scheduleSteps} from '../dist/index.js'
import {cardWidths, compare} from './engine.mjs'
import {scenarioGraphs} from './scenario-graphs.mjs'

test('while scrubbing, no visible relationship passes through a visible card, in either direction', async () => {
  const graphs = await scenarioGraphs()
  for (const graph of graphs.filter(candidate => candidate.name.endsWith(' before'))) {
    const after = graphs.find(other => other.name === graph.name.replace(/ before$/u, ' after'))
    for (const [from, to] of [
      [graph.extraction, after.extraction],
      [after.extraction, graph.extraction],
    ]) {
      const model = comparisonModel(from, to, await compare(from, to))
      const transition = await createGraphTransition(model, scheduleSteps(model), {
        ...graph.options,
        widths: await cardWidths(model.entities, true),
      })
      const failures = new Set()
      for (let index = 0; index <= 400; index++) {
        const frame = transition(index / 400)
        const cards = frame.nodes.filter(node => !node.group && node.opacity > 0.5)
        for (const edge of frame.edges.filter(candidate => !candidate.containment && candidate.opacity > 0.5)) {
          const points = sampleSpline(edge.points, 3)
          for (const card of cards) {
            if (card.id === edge.fromId || card.id === edge.toId) continue
            const [left, right, top, bottom] = [
              card.x - card.width / 2 + 2,
              card.x + card.width / 2 - 2,
              card.y - card.height / 2 + 2,
              card.y + card.height / 2 - 2,
            ]
            if (points.some(point => point.x > left && point.x < right && point.y > top && point.y < bottom)) {
              failures.add(`${edge.key} through ${card.id} at ${index / 400}`)
            }
          }
        }
      }
      assert.deepEqual([...failures].slice(0, 8), [], `${graph.name}${from === after.extraction ? ' (reverse)' : ''}`)
    }
  }
})
