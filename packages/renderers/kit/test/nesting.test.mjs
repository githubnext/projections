import {test} from 'node:test'
import assert from 'node:assert/strict'
import {boundariesHoldingChanges} from '../dist/graph-canvas/holds-changes.js'
import {labelGrounds} from '../dist/graph-canvas/label-grounds.js'

const node = (id, x, y, width, height, status = 'unchanged', group = false, opacity = 1) => ({
  id,
  x,
  y,
  width,
  height,
  status,
  group,
  renamed: false,
  opacity,
})

test('a boundary with an emphasized changed card, boundary or link drawn inside it holds changes; others do not', () => {
  const outer = node('outer', 0, 0, 400, 300, 'modified', true)
  const inner = node('inner', -80, 0, 180, 200, 'unchanged', true)
  const changed = node('card', -80, 0, 100, 60, 'added')
  const elsewhere = node('away', 400, 0, 100, 60, 'removed')
  const quiet = node('quiet', 300, 300, 200, 200, 'modified', true)
  const emphasis = () => 1
  assert.deepEqual([...boundariesHoldingChanges([outer, inner, changed, elsewhere, quiet], [], emphasis)].toSorted(), ['inner', 'outer'])
  // A changed card that isn't emphasized yet (before its step) is drawn plain.
  assert.deepEqual([...boundariesHoldingChanges([outer, changed], [], row => (row.id === 'card' ? 0 : 1))], [])
  // A changed relationship routed inside the boundary counts too; an unchanged one doesn't.
  const link = status => ({
    id: 'link',
    status,
    renamed: false,
    points: [
      {x: -150, y: -100},
      {x: 150, y: 100},
    ],
  })
  assert.deepEqual([...boundariesHoldingChanges([outer], [link('added')], emphasis)], ['outer'])
  assert.deepEqual([...boundariesHoldingChanges([outer], [link('unchanged')], emphasis)], [])
})

test("a boundary's heading stands on the tint of each boundary round it, outermost first, then its own", () => {
  const outer = node('outer', 0, 0, 400, 300, 'modified', true, 0.5)
  const middle = node('middle', 0, 0, 300, 200, 'unchanged', true)
  const inner = node('inner', 0, 0, 200, 100, 'added', true)
  const beside = node('beside', 500, 0, 100, 100, 'removed', true)
  const groups = [inner, beside, middle, outer]
  const emphasis = row => (row.id === 'inner' ? 0.4 : 1)
  // Each tint fades with its boundary; an unchanged one draws none; a boundary beside it is no ground.
  assert.deepEqual(labelGrounds(inner, groups, emphasis, new Set()), [
    {of: 'outer', change: 'modified', emphasis: 1, opacity: 0.5},
    {of: 'inner', change: 'added', emphasis: 0.4, opacity: 0.4},
  ])
  // Its own tint too, as the boundary draws it: the heading, fading with it again, lays that tint over the same one.
  const fading = {...inner, opacity: 0.5}
  assert.deepEqual(labelGrounds(fading, [fading], emphasis, new Set()), [{of: 'inner', change: 'added', emphasis: 0.4, opacity: 0.2}])
  // A boundary drawn neutral (holding changes, or not yet emphasized) is no tint.
  assert.deepEqual(labelGrounds(inner, groups, emphasis, new Set(['outer'])), [{of: 'inner', change: 'added', emphasis: 0.4, opacity: 0.4}])
  assert.deepEqual(
    labelGrounds(inner, groups, () => 0, new Set()),
    [],
  )
  // Renamed and changed, a boundary is drawn neutral too.
  assert.deepEqual(labelGrounds({...inner, renamed: true}, [{...inner, renamed: true}], emphasis, new Set()), [])
})
