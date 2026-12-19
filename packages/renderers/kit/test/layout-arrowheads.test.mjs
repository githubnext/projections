// The layout check that draws every arrowhead at every stage of every scenario, apart from layout.test.mjs so the test
// runner runs it beside its other files rather than after its other tests.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, createGraphTransition, extractionModel, scheduleSteps} from '../dist/index.js'
import {compare} from './engine.mjs'
import {scenarioGraphs} from './scenario-graphs.mjs'

test('every arrowhead points into its target card, and its shaft arrives the same way, at every stage of every scenario', async () => {
  const {drawnEdge, cardBox, edgeEnd, inwardNormal} = await import('../dist/index.js')
  const graphs = await scenarioGraphs()
  const failures = []
  const check = (frame, label) => {
    const nodes = new Map(frame.nodes.map(node => [node.id, node]))
    // A block's card's relationships end on its tray, as the canvas draws them.
    const blockOf = new Map(frame.blocks.flatMap(block => block.members.map(id => [id, block])))
    for (const edge of frame.edges.filter(
      candidate => !candidate.containment && nodes.has(candidate.fromId) && nodes.has(candidate.toId),
    )) {
      const from = edgeEnd(nodes.get(edge.fromId), blockOf.get(edge.fromId)),
        to = edgeEnd(nodes.get(edge.toId), blockOf.get(edge.toId))
      const arrow = drawnEdge(edge, from, to)
      const target = cardBox(to)
      const normal = inwardNormal(arrow.tip, target)
      // Head: from the middle of its flat base to its tip (its inner outline's corners are a corner radius inside).
      const [tip] = [...arrow.head.matchAll(/(-?[\d.]+),(-?[\d.]+)/gu)].map(match => ({
        x: Number(match[1]),
        y: Number(match[2]),
      }))
      const base = arrow.base
      const length = Math.hypot(tip.x - base.x, tip.y - base.y)
      const head = ((tip.x - base.x) * normal.x + (tip.y - base.y) * normal.y) / length
      // Shaft: its final tangent, at the base of the head.
      const numbers = [...arrow.d.matchAll(/(-?[\d.]+),(-?[\d.]+)/gu)].map(match => ({x: Number(match[1]), y: Number(match[2])}))
      const [control, end] = numbers.slice(-2)
      const tangent = Math.hypot(end.x - control.x, end.y - control.y)
      const shaft = ((end.x - control.x) * normal.x + (end.y - control.y) * normal.y) / tangent
      const onFace =
        Math.min(
          Math.abs(arrow.tip.y - target.y),
          Math.abs(arrow.tip.y - target.y - target.height),
          Math.abs(arrow.tip.x - target.x),
          Math.abs(arrow.tip.x - target.x - target.width),
        ) < 0.75
      if (!(head > 0.9) || !(shaft > 0.999) || !onFace || Math.hypot(end.x - base.x, end.y - base.y) > 0.05) {
        failures.push(`${label} ${edge.key}: head ${head.toFixed(2)}, shaft ${shaft.toFixed(2)}, on face ${onFace}`)
      }
    }
  }
  for (const graph of graphs) {
    if (graph.name.endsWith(' after')) continue
    if (graph.name.endsWith(' extraction')) {
      const model = extractionModel(graph.extraction)
      check((await createGraphTransition(model, [], graph.options))(1), graph.name)
      continue
    }
    const after = graphs.find(other => other.name === graph.name.replace(/ before$/u, ' after'))
    for (const [from, to, direction] of [
      [graph.extraction, after.extraction, 'forward'],
      [after.extraction, graph.extraction, 'reverse'],
    ]) {
      const model = comparisonModel(from, to, await compare(from, to))
      const transition = await createGraphTransition(model, scheduleSteps(model), graph.options)
      for (let index = 0; index <= 100; index++) check(transition(index / 100), `${graph.name} ${direction} @${index / 100}`)
    }
  }
  assert.deepEqual(failures.slice(0, 10), [])
})
