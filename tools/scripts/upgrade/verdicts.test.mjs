import assert from 'node:assert/strict'
import test from 'node:test'
import {describeDifferences, differences, disagreements, ratchet, verdicts} from './verdicts.mjs'

const change = (id, status, collection = 'entities') => ({id, collection, status, correspondence: 'exact', before: [id], after: [id]})

test('verdicts keep the changes that change, and what the comparator classifies', () => {
  const document = {
    comparison: {
      changes: [change('a', 'unchanged'), change('b', 'modified'), change('c', 'unchanged'), change('r', 'added', 'relationships')],
      metadata: {compatibility: {changes: {b: {level: 'unknown', rule: 'printed'}, c: {level: 'compatible', rule: 'x'}}}},
    },
  }
  assert.deepEqual(verdicts(document), {
    'entities b': {status: 'modified', correspondence: 'exact', level: 'unknown', rule: 'printed'},
    'entities c': {status: 'unchanged', correspondence: 'exact', level: 'compatible', rule: 'x'},
    'relationships r': {status: 'added', correspondence: 'exact'},
  })
})

test('disagreements name each change whose verdict differs, including one only a side has', () => {
  const expected = {'entities a': {status: 'modified', level: 'breaking'}, 'entities b': {status: 'added'}}
  const actual = {'entities a': {status: 'modified', level: 'unknown'}, 'entities b': {status: 'added'}, 'entities c': {status: 'modified'}}
  assert.deepEqual(
    disagreements(expected, actual).map(found => found.key),
    ['entities a', 'entities c'],
  )
})

test('differences find a fact one side lacks, and report it as absent', () => {
  const before = {data: {contract: {declaration: 'field', term: 'F'}}}
  const after = {data: {contract: {declaration: 'field', term: 'F', fieldRefKind: 'ref'}}}
  const found = differences(before, after)
  assert.deepEqual(found, [{path: 'data.contract.fieldRefKind', before: undefined, after: 'ref'}])
  assert.deepEqual(describeDifferences(found), ['data.contract.fieldRefKind: absent → "ref"'])
})

test('the ratchet wants every failure listed with a reason, and drops a listed one that passes', () => {
  const known = [
    {extractor: 'x', check: 'identity', reason: 'IDs changed'},
    {extractor: 'y', check: 'pair', reason: 'fixed since'},
    {extractor: 'z', check: 'pair', reason: ''},
    {extractor: 'skipped', check: 'pair', reason: 'needs .NET'},
  ]
  const failures = [
    {extractor: 'x', check: 'identity'},
    {extractor: 'new', check: 'pair'},
    {extractor: 'z', check: 'pair'},
  ]
  const ran = new Set(['x identity', 'y pair', 'z pair', 'new pair'])
  assert.deepEqual(ratchet(failures, known, ran), [
    'known.json: z pair has no reason: say why it fails',
    "new pair fails and isn't in known.json",
    'y pair passes now: remove it from known.json (the list only shrinks)',
  ])
})
