import assert from 'node:assert/strict'
import test from 'node:test'
import {parse} from 'yaml'
import {execFileSync} from 'node:child_process'
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {layout, layoutProblem, lower, staleVariances} from './considered-variances.mjs'

const text = `variances:
  # Kept together.
  a.rs:
    kind: cohesion
    reason: One table.
    metrics:
      scc.code_lines:
        max: 600
      scc.complexity:
        max: 80
  b.ts:
    kind: declarative
    reason: Long strings.
    metrics:
      filesystem.longest_line:
        max: 500
`
const measured = (...variances) => ({variances: variances.map(([subject, metric, actual]) => ({subject, metric, actual}))})

test('a variance at its file’s actual value is current', () => {
  const report = measured(['a.rs', 'scc.code_lines', 600], ['a.rs', 'scc.complexity', 80], ['b.ts', 'filesystem.longest_line', 500])
  assert.deepEqual(staleVariances(parse(text), report), [])
})

test('a variance above its file’s actual value, or one that no longer applies, is stale', () => {
  const report = measured(['a.rs', 'scc.code_lines', 590], ['a.rs', 'scc.complexity', 80])
  assert.deepEqual(
    staleVariances(parse(text), report).map(({subject, metric, actual}) => [subject, metric, actual]),
    [
      ['a.rs', 'scc.code_lines', 590],
      ['b.ts', 'filesystem.longest_line', undefined],
    ],
  )
})

test('a file past its variance (reported as a violation) keeps the variance', () => {
  const report = {
    ...measured(['a.rs', 'scc.code_lines', 600], ['a.rs', 'scc.complexity', 80]),
    violations: [{subject: 'b.ts', metric: 'filesystem.longest_line', actual: 510}],
  }
  assert.deepEqual(staleVariances(parse(text), report), [])
})

test('lowering steps a ceiling down to the actual value and removes a variance that no longer applies, keeping comments', () => {
  const report = measured(['a.rs', 'scc.code_lines', 590], ['a.rs', 'scc.complexity', 80])
  const lowered = lower(text, staleVariances(parse(text), report))
  assert.match(lowered, /# Kept together\./u)
  assert.deepEqual(parse(lowered), {
    variances: {
      'a.rs': {kind: 'cohesion', reason: 'One table.', metrics: {'scc.code_lines': {max: 590}, 'scc.complexity': {max: 80}}},
    },
  })
})

// Out of order and with no blank lines, as `considered variance add` writes it.
const unsorted = `variances:
  b.ts:
    kind: declarative
    reason: Long strings.
    metrics:
      filesystem.longest_line:
        max: 500
  # Kept together.
  a.rs:
    kind: cohesion
    reason: One table.
    metrics:
      scc.code_lines:
        max: 600
`

test('the variances are laid out sorted by path with a blank line before each, comments kept, and stay so', () => {
  assert.ok(layoutProblem(unsorted))
  const laidOut = layout(unsorted)
  assert.equal(
    laidOut,
    `variances:
  # Kept together.
  a.rs:
    kind: cohesion
    reason: One table.
    metrics:
      scc.code_lines:
        max: 600

  b.ts:
    kind: declarative
    reason: Long strings.
    metrics:
      filesystem.longest_line:
        max: 500
`,
  )
  assert.equal(layout(laidOut), laidOut)
  assert.equal(layoutProblem(laidOut), undefined)
  assert.deepEqual(parse(laidOut), parse(unsorted))
})

test('lowering leaves the variances laid out', () => {
  const lowered = lower(
    unsorted,
    staleVariances(parse(unsorted), measured(['a.rs', 'scc.code_lines', 590], ['b.ts', 'filesystem.longest_line', 500])),
  )
  assert.equal(layoutProblem(lowered), undefined)
})

test('an anchor sorting would put after its alias moves to its first use, the data unchanged', () => {
  const anchored = `variances:
  b.rs:
    metrics:
      scc.complexity:
        max: 60
    reason: &proofs 'Proofs count as branches.'
  a.rs:
    metrics:
      scc.complexity:
        max: 70
    reason: *proofs
`
  const laidOut = layout(anchored)
  assert.deepEqual(parse(laidOut), parse(anchored))
  assert.ok(laidOut.indexOf('&proofs') < laidOut.indexOf('*proofs'))
  assert.equal(layoutProblem(laidOut), undefined)
})

test('an anchored mapping moved to its first use keeps the anchors nested in it ahead of their aliases', () => {
  const nested = `variances:
  z.rs:
    metrics: &entry
      scc.complexity:
        max: 60
        reason: &proofs 'Proofs count as branches.'
  b.rs:
    metrics:
      scc.complexity:
        max: 70
        reason: *proofs
  a.rs:
    metrics: *entry
`
  const laidOut = layout(nested)
  assert.deepEqual(parse(laidOut), parse(nested))
  assert.ok(laidOut.indexOf('&entry') < laidOut.indexOf('*entry'))
  assert.ok(laidOut.indexOf('&proofs') < laidOut.indexOf('*proofs'))
  assert.equal(layoutProblem(laidOut), undefined)
})

test('an anchor moved to its first use leaves each place its own comment', () => {
  const commented = `variances:
  b.rs:
    reason: &proofs 'Proofs count as branches.' # where it was said
  a.rs:
    reason: *proofs # the same reason
`
  const laidOut = layout(commented)
  assert.match(laidOut, /a\.rs:\n {4}reason: &proofs 'Proofs count as branches\.' # the same reason\n/u)
  assert.match(laidOut, /b\.rs:\n {4}reason: \*proofs # where it was said\n/u)
})

test('an anchor name used twice keeps each alias bound to the value it had', () => {
  const reused = `variances:
  b.rs:
    reason: &proofs 'B'
  c.rs:
    reason: *proofs
  a.rs:
    reason: &proofs 'A'
  d.rs:
    reason: *proofs
`
  const laidOut = layout(reused)
  assert.deepEqual(parse(laidOut), parse(reused))
  assert.equal(parse(laidOut).variances['d.rs'].reason, 'A')
  assert.equal(layoutProblem(laidOut), undefined)
})

test('an alias to an anchor before the variances stays, and later aliases are still put after their anchors', () => {
  const outside = `kinds:
  rust: &rust
    - '**/*.rs'
variances:
  b.rs:
    kinds: *rust
    reason: &proofs 'Proofs count as branches.'
  a.rs:
    kinds: *rust
    reason: *proofs
`
  const laidOut = layout(outside)
  assert.deepEqual(parse(laidOut), parse(outside))
  assert.ok(laidOut.indexOf('&proofs') < laidOut.indexOf('*proofs'))
  assert.equal(layoutProblem(laidOut), undefined)
})

test('laid out, a ceiling lowered on one side and the next variance renamed on the other merge without a conflict', () => {
  const base = layout(unsorted)
  const ours = base.replace('max: 600', 'max: 590')
  const theirs = layout(base.replace('b.ts:', 'c.ts:'))
  const directory = mkdtempSync(join(tmpdir(), 'considered-merge-'))
  try {
    for (const [name, version] of [
      ['ours', ours],
      ['base', base],
      ['theirs', theirs],
    ]) {
      writeFileSync(join(directory, name), version)
    }
    // git merge-file exits with the number of conflicts.
    execFileSync('git', ['merge-file', join(directory, 'ours'), join(directory, 'base'), join(directory, 'theirs')])
    const merged = readFileSync(join(directory, 'ours'), 'utf8')
    assert.deepEqual(Object.keys(parse(merged).variances), ['a.rs', 'c.ts'])
    assert.equal(parse(merged).variances['a.rs'].metrics['scc.code_lines'].max, 590)
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
})
