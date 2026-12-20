import {test} from 'node:test'
import assert from 'node:assert/strict'
import {alignedItems, alignSequences, lineDiff, removalsFirst, splitLines, wordTokens} from '../dist/presentation.js'

/** Steps as a compact string: `=` kept, `-` removed, `+` added, each with its index or indices. */
const spelled = steps =>
  steps
    .map(step => {
      if (step.op === 'same') return `=${step.before}.${step.after}`
      if (step.op === 'removed') return `-${step.before}`
      return `+${step.after}`
    })
    .join(' ')

/** The longest-common-subsequence walk the word and list diffs used before `alignSequences`: keep, else remove, else add. */
function lcsWalk(a, b) {
  const width = b.length + 1
  const common = new Uint32Array((a.length + 1) * width)
  const at = (i, j) => common[i * width + j] ?? 0
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      common[i * width + j] = a[i] === b[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1))
    }
  }
  const steps = []
  let i = 0
  let j = 0
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) steps.push({op: 'same', before: i++, after: j++})
    else if (i < a.length && (j >= b.length || at(i + 1, j) >= at(i, j + 1))) steps.push({op: 'removed', before: i++})
    else steps.push({op: 'added', after: j++})
  }
  return steps
}

/** Myers' classic forward search and backtrack, as the text-diff renderer ran it before `alignSequences`. */
function classicMyers(a, b) {
  const n = a.length
  const m = b.length
  const offset = n + m + 1
  const v = new Int32Array(2 * (n + m) + 3)
  const trace = []
  let distance = -1
  for (let d = 0; d <= n + m && distance < 0; d++) {
    trace.push(v.slice(offset - d, offset + d + 1))
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && v[offset + k - 1] < v[offset + k + 1]) ? v[offset + k + 1] : v[offset + k - 1] + 1
      let y = x - k
      while (x < n && y < m && a[x] === b[y]) {
        x++
        y++
      }
      v[offset + k] = x
      if (x >= n && y >= m) {
        distance = d
        break
      }
    }
  }
  const steps = []
  let x = n
  let y = m
  for (let d = distance; d > 0; d--) {
    const at = k => trace[d][k + d]
    const k = x - y
    const down = k === -d || (k !== d && at(k - 1) < at(k + 1))
    const priorK = down ? k + 1 : k - 1
    const priorX = at(priorK)
    while (x > priorX && y > priorX - priorK) steps.push({op: 'same', before: --x, after: --y})
    if (down) steps.push({op: 'added', after: --y})
    else steps.push({op: 'removed', before: --x})
  }
  while (x > 0 && y > 0) steps.push({op: 'same', before: --x, after: --y})
  return steps.toReversed()
}

/** A seeded generator (mulberry32), so every run compares the same sequences. */
function random(seed) {
  let state = seed
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t ^= t + Math.imul(t ^ (t >>> 7), 61 | t)
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32
  }
}

/** Pairs of short sequences over small alphabets, where equally short alignments abound: half unrelated, half edited. */
function* pairs(count) {
  const next = random(7)
  const sequence = (length, letters) => Array.from({length: Math.floor(next() * length)}, () => 'abcdef'[Math.floor(next() * letters)])
  for (let index = 0; index < count; index++) {
    const letters = 1 + Math.floor(next() * 6)
    const length = index % 10 === 0 ? 60 : 14
    const a = sequence(length, letters)
    const b = next() < 0.5 ? sequence(length, letters) : a.map(item => (next() < 0.3 ? 'z' : item)).filter(() => next() < 0.9)
    yield [a, b]
  }
}

const unlimited = {budget: Infinity, maxDistance: Infinity}

test('alignSequences in reading order is the longest-common-subsequence walk, step for step', () => {
  for (const [a, b] of pairs(20_000)) {
    assert.equal(spelled(alignSequences(a, b, String, unlimited).steps), spelled(lcsWalk(a, b)), `${a.join('')} → ${b.join('')}`)
  }
})

test("alignSequences in classic order is Myers' backtrack, step for step", () => {
  for (const [a, b] of pairs(20_000)) {
    assert.equal(
      spelled(alignSequences(a, b, String, {...unlimited, ties: 'classic'}).steps),
      spelled(classicMyers(a, b)),
      `${a.join('')} → ${b.join('')}`,
    )
  }
})

test('alignSequences compares items by key and spells both sequences', () => {
  const before = [{name: 'a'}, {name: 'b'}, {name: 'c'}]
  const after = [{name: 'b'}, {name: 'c'}, {name: 'd'}]
  const {steps, minimal} = alignSequences(before, after, item => item.name)
  assert.equal(minimal, true)
  assert.equal(spelled(steps), '-0 =1.0 =2.1 +2')
  assert.deepEqual(
    alignedItems(before, after, steps).map(({op, item}) => `${op}:${item.name}`),
    ['removed:a', 'same:b', 'same:c', 'added:d'],
  )
})

test('alignSequences past its limits keeps the common ends and replaces the middle whole', () => {
  const guarded = alignSequences([...'xabcx'], [...'xdefx'], String, {trim: true, maxDistance: 2})
  assert.equal(guarded.minimal, false)
  assert.equal(spelled(guarded.steps), '=0.0 -1 -2 -3 +1 +2 +3 =4.4')
  // With one side of the middle empty there is only one alignment, so no limit stops it.
  const grown = alignSequences([...'ab'], [...'axyzb'], String, {trim: true, maxDistance: 0})
  assert.equal(grown.minimal, true)
  assert.equal(spelled(grown.steps), '=0.0 +1 +2 +3 =1.4')
  assert.equal(alignSequences([...'abcd'], [...'wxyz'], String, {budget: 10}).minimal, false)
})

test('alignSequences of sequences of very different lengths holds no more than a table of every pair', () => {
  // Myers' search alone would hold billions of slots here.
  const disjoint = alignSequences(
    Array.from({length: 64}, (_, index) => `a${index}`),
    Array.from({length: 70_000}, (_, index) => `b${index}`),
    String,
    unlimited,
  )
  assert.equal(disjoint.minimal, true)
  assert.equal(disjoint.steps.length, 70_064)
})

test('alignSequences of sequences of very different lengths stays fast', () => {
  const long = Array.from({length: 200_000}, (_, index) => String(index % 7))
  const {steps, minimal} = alignSequences(['3'], long, String, unlimited)
  assert.equal(minimal, true)
  assert.equal(steps.filter(step => step.op === 'same').length, 1)
})

test('removalsFirst moves each run of changes to its removals, then its additions', () => {
  const steps = [
    {op: 'added', after: 0},
    {op: 'removed', before: 0},
    {op: 'same', before: 1, after: 1},
    {op: 'added', after: 2},
  ]
  assert.equal(spelled(removalsFirst(steps)), '-0 +0 =1.1 +2')
})

test('splitLines keeps terminators and wordTokens spells its text', () => {
  assert.deepEqual(splitLines('a\r\nb\nc'), [
    {text: 'a', eol: '\r\n'},
    {text: 'b', eol: '\n'},
    {text: 'c', eol: ''},
  ])
  assert.deepEqual(wordTokens('Run it, twice.'), ['Run', ' ', 'it', ',', ' ', 'twice', '.'])
})

test('lineDiff compares lines with their terminators, removals first', () => {
  const diff = lineDiff('a\nb\nc\n', 'a\nB\nc')
  assert.equal(diff.minimal, true)
  assert.equal(spelled(diff.steps), '=0.0 -1 -2 +1 +2')
})
