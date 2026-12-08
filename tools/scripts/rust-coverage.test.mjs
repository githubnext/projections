import assert from 'node:assert/strict'
import test from 'node:test'
import {evaluate, ranges, uncovered} from './rust-coverage.mjs'

const file = (path, lines, regions) => ({
  path,
  summary: {lines: {count: lines[1], covered: lines[0]}, regions: {count: regions[1], covered: regions[0]}},
})

test('a threshold sums its own files and holds the sum to both percentages', () => {
  const files = [
    file('packages/cli/src/record.rs', [90, 100], [80, 100]),
    file('packages/cli/src/record/tests.rs', [0, 100], [0, 100]),
    file('packages/cli/src/verification.rs', [50, 50], [50, 50]),
  ]
  const both = evaluate({paths: ['packages/cli/src/record.rs', 'packages/cli/src/verification.rs'], lines: 90, regions: 86}, files)
  assert.deepEqual(both.files, ['packages/cli/src/record.rs', 'packages/cli/src/verification.rs'])
  assert.deepEqual(both.lines, {count: 150, covered: 140, percent: (100 * 140) / 150})
  assert.equal(both.passes, true)
  assert.equal(evaluate({paths: ['packages/cli/src/record.rs'], lines: 90, regions: 80}, files).passes, true)
  assert.equal(evaluate({paths: ['packages/cli/src/record.rs'], lines: 90, regions: 81}, files).passes, false)
  assert.equal(evaluate({paths: ['packages/cli/src/record.rs'], lines: 91, regions: 80}, files).passes, false)
  assert.deepEqual(evaluate({paths: ['packages/cli/src/**'], lines: 0, regions: 0}, files).files.length, 3)
})

test('a threshold whose globs match no file fails, whatever its percentages', () => {
  const result = evaluate({paths: ['packages/gone/src/**'], lines: 0, regions: 0}, [file('packages/engine/src/lib.rs', [1, 1], [1, 1])])
  assert.equal(result.passes, false)
  assert.deepEqual(result.files, [])
})

test('uncovered lines come from lcov line records with no hits, as ranges', () => {
  const lcov = ['SF:/repo/a.rs', 'DA:1,3', 'DA:2,0', 'DA:3,0', 'DA:5,0', 'end_of_record', 'SF:/repo/b.rs', 'DA:7,1', 'end_of_record'].join(
    '\n',
  )
  const missing = uncovered(lcov, path => path.replace('/repo/', ''))
  assert.deepEqual([...missing], [['a.rs', [2, 3, 5]]])
  assert.equal(ranges(missing.get('a.rs')), '2-3, 5')
  assert.equal(ranges([9, 1, 2, 3, 7]), '1-3, 7, 9')
})
