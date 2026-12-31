import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {test} from 'node:test'
import Ajv2020 from 'ajv/dist/2020.js'
import {exceptionAdvice, exceptionFindings, rejectionAdvice, ruleOutcome, unexceptedViolations} from '../dist/index.js'

const fixtures = JSON.parse(readFileSync(new URL('../fixtures/verifications.json', import.meta.url), 'utf8')).cases
const validate = new Ajv2020({strict: true, strictTuples: false}).compile(
  JSON.parse(readFileSync(new URL('../schemas/verification/v0.json', import.meta.url), 'utf8')),
)

test('the verification documents the rules evaluator made are valid verification documents', () => {
  for (const [name, document] of Object.entries(fixtures)) {
    assert.equal(validate(document), true, `${name}: ${JSON.stringify(validate.errors)}`)
  }
})

test('a verification reads as projections enforce prints it: stale, moved and loose exceptions, and why a match was rejected', () => {
  const results = fixtures.exceptions.results
  const [layers, network, dependencies] = results
  assert.deepEqual(exceptionFindings(layers), [
    {exception: '/rules/0/exceptions/2', problem: 'stale'},
    {exception: '/rules/0/exceptions/3', problem: 'moved', renames: {'ui-old': 'ui-dashboard'}},
  ])
  assert.deepEqual(exceptionFindings(dependencies), [{exception: '/rules/2/exceptions/0', problem: 'loose'}])
  assert.deepEqual(
    [...exceptionFindings(layers), ...exceptionFindings(dependencies)].map(finding => exceptionAdvice(finding)),
    [
      'The exception at /rules/0/exceptions/2 matches no violation: the debt it recorded is gone, so remove it (projections enforce --record).',
      'The exception at /rules/0/exceptions/3 names items the extraction declares renamed (ui-old → ui-dashboard); projections enforce --record moves it, keeping its reason.',
      'The budget at /rules/2/exceptions/0 is above the violations it covers: lower it (projections enforce --record).',
    ],
  )
  const code = text => `\`${text}\``
  assert.equal(
    exceptionAdvice(exceptionFindings(layers)[1], code),
    'The exception at `/rules/0/exceptions/3` names items the extraction declares renamed (`ui-old` → `ui-dashboard`); `projections enforce --record` moves it, keeping its reason.',
  )
  // A rejected violation is unexcepted, with the entry that matched it and why.
  const rejected = [...unexceptedViolations(layers), ...unexceptedViolations(network)].map(violation => rejectionAdvice(violation))
  assert.deepEqual(rejected, [
    undefined,
    "The entry at /rules/0/exceptions/1 matches but doesn't accept it: a relationship of the violation is outside the entry's `via`.",
    undefined,
    "The entry at /rules/1/exceptions/0 matches but doesn't accept it: 2 violations on `api`, more than the budget of 1.",
    "The entry at /rules/1/exceptions/0 matches but doesn't accept it: 2 violations on `api`, more than the budget of 1.",
    undefined,
  ])
  // Exceptions judged against another identity version, or a supplied extraction, are never found stale, moved or loose.
  for (const name of ['outdated-exceptions', 'supplied-extraction']) {
    assert.deepEqual(fixtures[name].results.flatMap(exceptionFindings), [], name)
  }
})

test("a rule's outcome agrees with its enforcement: exceptions that fail it are named, never a bare pass", () => {
  const [layers, network, dependencies] = fixtures.exceptions.results
  assert.deepEqual([layers, network, dependencies].map(ruleOutcome), [
    'violation, 1 stale exception, 1 moved exception',
    'violation',
    'excepted, 1 loose budget',
  ])
  const clean = {outcome: 'pass', violations: [], staleExceptions: [], looseExceptions: [], movedExceptions: []}
  assert.equal(ruleOutcome(clean), 'pass')
  // Nothing violates the rule, but its exceptions are stale: it fails, and says why.
  assert.equal(ruleOutcome({...clean, staleExceptions: ['/rules/0/exceptions/0', '/rules/0/exceptions/1']}), '2 stale exceptions')
  assert.equal(ruleOutcome(fixtures.inconclusive.results[3]), 'inconclusive')
})

test("a generated violation's words are its catalog's message and arguments; a rule's own message has none", () => {
  const results = fixtures.exceptions.results
  const byRule = rule => results.find(result => result.rule === rule).violations
  const [first] = byRule('ui-never-uses-db')
  assert.deepEqual(first.words, [
    {
      id: 'rules.relation-forbidden',
      args: {
        source: 'ui-admin',
        target: 'db',
        kind: 'depends',
        kinds: ['depends'],
        rule: 'ui-never-uses-db',
        description: 'The UI reaches the database only through the API.',
      },
    },
  ])
  assert.ok(byRule('owned').every(violation => violation.words === undefined))
  const document = structuredClone(fixtures.exceptions)
  const violation = document.results[0].violations[0]
  for (const words of [
    [],
    [{id: 'relation-forbidden', args: {}}],
    [{id: 'rules.Relation', args: {}}],
    [{id: 'rules.cycle', args: {members: [['a']]}}],
    [{id: 'rules.cycle', args: {members: {a: 1}}}],
    [{id: 'rules.cycle'}],
    Array.from({length: 5}, () => ({id: 'rules.cycle', args: {}})),
  ]) {
    violation.words = words
    assert.equal(validate(document), false, JSON.stringify(words))
  }
})
