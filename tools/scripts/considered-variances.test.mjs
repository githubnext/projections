import assert from 'node:assert/strict'
import test from 'node:test'
import {parse} from 'yaml'
import {lower, staleVariances} from './considered-variances.mjs'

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
