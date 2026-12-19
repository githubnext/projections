import {test} from 'node:test'
import assert from 'node:assert/strict'
import {changeMarkDrawing} from '../dist/react.js'

test('+ and − are bars on whole pixels, the same length, crossing at their middle', () => {
  const added = changeMarkDrawing('added')
  const removed = changeMarkDrawing('removed')
  for (const bar of [...added.bars, ...removed.bars]) {
    for (const value of [bar.x, bar.y, bar.width, bar.height]) assert.ok(Number.isInteger(value), JSON.stringify(bar))
  }
  const [across, down] = added.bars
  assert.deepEqual(removed.bars, [across])
  assert.equal(across.width, down.height)
  assert.equal(across.y + across.height / 2, added.centre)
  assert.equal(down.x + down.width / 2, across.x + across.width / 2)
  assert.equal(down.y + down.height / 2, added.centre)
})

test('~ is one even wave as long as the bars: level ends on their centre line, equal crest and trough', () => {
  const {wave, centre, stroke, bars} = changeMarkDrawing('modified')
  const [across] = changeMarkDrawing('added').bars
  const first = wave[0]
  const last = wave.at(-1)
  assert.equal(first[1], centre)
  assert.ok(Math.abs(last[1] - centre) < 1e-9)
  // Its round caps reach the bars' ends.
  assert.equal(first[0] - stroke / 2, across.x)
  assert.equal(last[0] + stroke / 2, across.x + across.width)
  const ys = wave.map(([, y]) => y)
  assert.ok(Math.abs(centre - Math.min(...ys) - (Math.max(...ys) - centre)) < 1e-9)
  // Crest first, as a tilde rises from its left.
  assert.ok(ys.indexOf(Math.min(...ys)) < ys.indexOf(Math.max(...ys)))
  assert.deepEqual(bars, [])
})
