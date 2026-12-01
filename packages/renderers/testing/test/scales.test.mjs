import assert from 'node:assert/strict'
import {test} from 'node:test'
import {scaleFailures} from '../dist/src/checks/comparison/scales.js'

const mark = (scale, width, height = 12, lengths = []) => ({scale, size: [width, height], lengths})

test('a shared scale may differ from an unchanged comparison by one factor, per scale', () => {
  // Before alone scales its largest bar to 200px; over both revisions it is 100px (After's is twice as large).
  const pairs = [
    {key: 'a', shown: [mark('lines', 100), mark('files', 40)], reference: [mark('lines', 200), mark('files', 40)]},
    {key: 'b', shown: [mark('lines', 50)], reference: [mark('lines', 100)]},
    {key: 'c', shown: [mark('lines', 0)], reference: [mark('lines', 0)]},
  ]
  assert.deepEqual(scaleFailures(pairs, 'Before (progress 0)'), [])
})

test('a mark off its scale’s factor, or a different set of marks, fails', () => {
  const off = scaleFailures(
    [
      {key: 'a', shown: [mark('lines', 100)], reference: [mark('lines', 200)]},
      {key: 'b', shown: [mark('lines', 80)], reference: [mark('lines', 100)]},
    ],
    'Before (progress 0)',
  )
  assert.equal(off.length, 1)
  assert.match(
    off[0],
    /"b" draws a mark on scale "lines" 80px long where an unchanged comparison draws it 100px, but the scale's other marks are ×0\.500/u,
  )
  const missing = scaleFailures([{key: 'a', shown: [mark('lines', 100)], reference: []}], 'After (progress 1)')
  assert.match(missing[0], /"a" draws marks on scales \[lines\] where an unchanged comparison draws \[\]/u)
  // Rounding to half pixels is within tolerance.
  assert.deepEqual(
    scaleFailures(
      [
        {key: 'a', shown: [mark('lines', 100)], reference: [mark('lines', 200)]},
        {key: 'b', shown: [mark('lines', 33.5)], reference: [mark('lines', 66)]},
      ],
      'Before',
    ),
    [],
  )
})

test('a mark drawn from nothing, or lengths off the factor, fail; lengths on it pass', () => {
  const grown = scaleFailures([{key: 'a', shown: [mark('lines', 100)], reference: [mark('lines', 0)]}], 'After (progress 1)')
  assert.match(grown[0], /"a" draws a mark on scale "lines" 100px long where an unchanged comparison draws it 0px: no one factor/u)
  // A fixed-size gradient bar draws its value in its stops: each scales by the factor, the box stays the same.
  const stops = (value, box = 100) => mark('lines', box, 12, [0, value, value, 100])
  assert.deepEqual(
    scaleFailures(
      [
        {key: 'a', shown: [stops(20)], reference: [stops(40)]},
        {key: 'b', shown: [stops(30)], reference: [stops(60)]},
      ],
      'Before',
    ),
    [],
  )
  const off = scaleFailures(
    [
      {key: 'a', shown: [stops(20)], reference: [stops(40)]},
      {key: 'b', shown: [stops(50)], reference: [stops(60)]},
    ],
    'Before',
  )
  assert.equal(off.length, 1)
  assert.match(
    scaleFailures([{key: 'a', shown: [mark('lines', 10, 12, [5])], reference: [mark('lines', 10)]}], 'Before')[0],
    /with 1 lengths where an unchanged comparison draws 0/u,
  )
})
