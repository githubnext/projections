import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  alignedItems,
  alignSequences,
  keptShare,
  lineDiff,
  passageDiff,
  removalsFirst,
  sentenceTokens,
  splitLines,
  wordTokens,
} from '../dist/presentation.js'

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

test('sentenceTokens spells its passage and never ends a sentence inside inline code', () => {
  const passage = 'Call `client.send()` once. Is it done?  Yes!\nThen `a. b` waits.'
  const sentences = sentenceTokens(passage)
  assert.deepEqual(sentences, ['Call `client.send()` once. ', 'Is it done?  ', 'Yes!\n', 'Then `a. b` waits.'])
  assert.equal(sentences.join(''), passage)
  // An unclosed backtick is literal, so a sentence may end after it.
  assert.deepEqual(sentenceTokens('Type ` here. Then go.'), ['Type ` here. ', 'Then go.'])
  // Every line break ends a sentence, a lone carriage return as well as a line feed.
  for (const lineBreak of ['\n', '\r\n', '\r']) {
    assert.deepEqual(sentenceTokens(`First line${lineBreak}Second line`), [`First line${lineBreak}`, 'Second line'])
  }
})

test("keptShare is the share of the longer side's words kept in order, punctuation aside", () => {
  assert.equal(keptShare('The cache holds orders.', 'The cache holds orders!'), 1)
  assert.equal(keptShare('The cache holds orders.', 'The cache holds every order.'), 3 / 5)
  assert.equal(keptShare('Alpha beta.', 'Gamma delta.'), 0)
  assert.equal(keptShare('', 'Gamma.'), 0)
})

/** A passage of `count` numbered sentences, with `edits` replacing some of them by index. */
const passage = (count, edits = {}) =>
  Array.from({length: count}, (_, index) => edits[index] ?? `Sentence ${index} stays as it is.`).join(' ')

test('passageDiff draws a change with one sentence of context on each side and counts the rest', () => {
  const diff = passageDiff(passage(10), passage(10, {5: 'Sentence 5 stays as it was.'}))
  assert.equal(diff.hunks.length, 1)
  const [hunk] = diff.hunks
  assert.equal(hunk.earlier, 4)
  assert.deepEqual(
    hunk.parts.map(part => part.op),
    ['same', 'changed', 'same'],
  )
  assert.deepEqual(hunk.parts[0], {op: 'same', before: 'Sentence 4 stays as it is. ', after: 'Sentence 4 stays as it is. '})
  assert.deepEqual(hunk.parts[1], {
    op: 'changed',
    before: 'Sentence 5 stays as it is. ',
    after: 'Sentence 5 stays as it was. ',
    rewrite: false,
  })
  assert.equal(diff.later, 3)
})

test('passageDiff keeps changes whose context would meet in one hunk, and counts what lies between others', () => {
  const near = passageDiff(passage(10), passage(10, {2: 'Two changed.', 4: 'Four changed.'}))
  assert.equal(near.hunks.length, 1)
  assert.deepEqual(
    near.hunks[0].parts.map(part => part.op),
    ['same', 'changed', 'same', 'changed', 'same'],
  )
  const far = passageDiff(passage(12), passage(12, {2: 'Two changed.', 8: 'Eight changed.'}))
  assert.deepEqual(
    far.hunks.map(hunk => hunk.earlier),
    [1, 3],
  )
  assert.equal(far.later, 2)
})

test('passageDiff marks a change that keeps under half the words a rewrite', () => {
  const before = 'Orders wait in a queue. The worker takes the oldest first and retries twice.'
  const after = 'Orders wait in a queue. Each region runs its own pool, which scales with demand.'
  const changed = passageDiff(before, after).hunks[0].parts.find(part => part.op === 'changed')
  assert.equal(changed.rewrite, true)
  const light = passageDiff(before, 'Orders wait in a queue. The worker takes the newest first and retries twice.')
  assert.equal(light.hunks[0].parts.find(part => part.op === 'changed').rewrite, false)
  // Sentences only added or only removed are never a rewrite.
  const added = passageDiff(before, `${before} It logs each retry.`)
  assert.deepEqual(added.hunks[0].parts.at(-1), {op: 'changed', before: '', after: 'It logs each retry.', rewrite: false})
})

test('keptShare and passageDiff of very long passages stay within the default limits', () => {
  const words = prefix => Array.from({length: 40_000}, (_, index) => `${prefix}${index}`).join(' ')
  const started = performance.now()
  assert.equal(keptShare(`Same start ${words('a')} same end`, `Same start ${words('b')} same end`), 4 / 40_004)
  const many = count => Array.from({length: count}, (_, index) => `Sentence ${index} stays.`).join(' ')
  const diff = passageDiff(many(20_000), many(20_000).replace('Sentence 10000 stays.', 'Sentence 10000 moved.'))
  assert.equal(diff.hunks.length, 1)
  assert.ok(performance.now() - started < 5000, 'the limits bound the work')
})

test("passageDiff keeps each side's wording of an unchanged sentence, so both sides rejoin", () => {
  const [hunk] = passageDiff('One. Two.', 'One.').hunks
  assert.deepEqual(hunk.parts, [
    {op: 'same', before: 'One. ', after: 'One.'},
    {op: 'changed', before: 'Two.', after: '', rewrite: false},
  ])
  const side = name => hunk.parts.map(part => part[name]).join('')
  assert.equal(side('before'), 'One. Two.')
  assert.equal(side('after'), 'One.')
})

test('sentenceTokens of a long passage with many code spans stays fast', () => {
  const coded = Array.from({length: 40_000}, (_, index) => `Call \`step.${index}\` now.`).join(' ')
  const started = performance.now()
  assert.equal(sentenceTokens(coded).length, 40_000)
  assert.ok(performance.now() - started < 1000, 'one pass over the code spans')
  // A long run of punctuation with no space after it is one sentence, found without backtracking.
  const dots = `Wait${'.'.repeat(64_000)}then go. On.`
  assert.deepEqual(sentenceTokens(dots), [`Wait${'.'.repeat(64_000)}then go. `, 'On.'])
  assert.deepEqual(sentenceTokens('Really?! Yes... fine.'), ['Really?! ', 'Yes... ', 'fine.'])
  assert.ok(performance.now() - started < 1000, 'linear in the passage')
})

test('passageDiff of the same passage has no hunks and counts every sentence', () => {
  assert.deepEqual(passageDiff(passage(3), passage(3)), {hunks: [], later: 3})
  // A sentence that only gained or lost the space after it is the same sentence.
  assert.deepEqual(passageDiff('One. Two.', 'One. Two. ').hunks, [])
})
