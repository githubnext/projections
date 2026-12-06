import {test} from 'node:test'
import assert from 'node:assert/strict'
import {corridorLanes, corridorWidth, routeBoxEdge, trackSpacing} from '../dist/index.js'

// A row of cards between a source and a target below and far to its left: every gap between them is as near the way.
const row = [0, 160, 320, 480, 640].map(x => ({x, y: 120, width: 100, height: 40}))
const source = {x: 640, y: 0, width: 100, height: 40}
const target = {x: -60, y: 300, width: 100, height: 40}

/** The x of a path's longest vertical run. */
function verticalRun(d) {
  const points = [...d.matchAll(/(-?[\d.]+)[ ,](-?[\d.]+)/gu)].map(match => ({x: Number(match[1]), y: Number(match[2])}))
  let best
  for (let index = 1; index < points.length; index++) {
    const [a, b] = [points[index - 1], points[index]]
    if (Math.abs(a.x - b.x) < 0.01 && (!best || Math.abs(b.y - a.y) > best.length)) best = {x: a.x, length: Math.abs(b.y - a.y)}
  }
  return best?.x
}

test('a drafted route drops down the corridor beside its card, of those as near, on its lane, kept inside the corridor', () => {
  const routed = routeBoxEdge(source, target, row)
  assert.equal(routed.corridor?.x, 610)
  assert.equal(verticalRun(routed.d), 610)
  assert.equal(verticalRun(routeBoxEdge(source, target, row, 'curved', {}, undefined, [], 7).d), 617)
  // A lane wider than the corridor stops at its side, clear of the card.
  assert.equal(verticalRun(routeBoxEdge(source, target, row, 'curved', {}, undefined, [], 100).d), 640 - corridorWidth(1) / 2)
})

test('runs sharing a corridor take lanes a track apart: from the left on the left, later entries outermost, a trunk on one', () => {
  const run = (x, y, top) => ({start: {x, y}, end: {x: 0, y: 500}, x: 100, top, bottom: 400})
  const lanes = corridorLanes([
    run(0, 0, 50),
    run(200, 100, 150),
    run(0, 100, 150),
    // Leaves with the first, as a trunk.
    run(0, 0, 50),
    // Down another corridor, and down this one where the others aren't.
    {...run(0, 0, 50), x: 500},
    {...run(0, 0, 420), top: 420, bottom: 480},
    undefined,
  ])
  assert.deepEqual(lanes, [0, trackSpacing, -trackSpacing, 0, 0, 0, 0])
})
