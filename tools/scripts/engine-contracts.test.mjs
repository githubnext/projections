import {test} from 'node:test'
import assert from 'node:assert/strict'
import {Linter} from 'eslint'
import {engineContractsRule} from './engine-contracts.mjs'

const linter = new Linter({configType: 'flat'})
const flagged = code =>
  linter.verify(code, {
    languageOptions: {ecmaVersion: 'latest', sourceType: 'module', parserOptions: {ecmaFeatures: {jsx: true}}},
    rules: {'no-restricted-syntax': engineContractsRule},
  }).length

test('code outside the engine that re-derives its pairing or review is flagged', () => {
  for (const code of [
    'before.provenance.definitionDigest !== after.provenance.definitionDigest',
    'a.provenance.definitionDigest == b.provenance.definitionDigest',
    'isDeepStrictEqual(before.provenance.definition, after.provenance.definition)',
    'util.isDeepStrictEqual(before.provenance.definition, other)',
    'sameJson(withoutPresentation(value.before.provenance.definition), right)',
    'const {presentation, ...rest} = definition',
    'document.comparison.changes.length > 0',
    'if (!comparison.changes.length) skip()',
    'comparison.changes.some(change => change.status !== "unchanged")',
    // Counts of changes decided on, kept or shown: each is the engine's review.
    'const count = comparison.changes.filter(change => !variedWithin(change)).length',
    'const changes = scenario.subject.comparison.changes.filter(change => change.status !== "unchanged").length',
    'if (comparison.changes.filter(change => change.status === "added").length > 0) show()',
    'say(comparison.changes.filter(isChange).length ? "changed" : "nothing changed")',
    'say(!subject.comparison.changes.filter(isChange).length)',
    'say(`${comparison.changes.filter(isChange).length} changes`)',
    'say(`${subject.comparison.changes.length.toLocaleString()} changes`)',
    'const p = <p>{comparison.changes.filter(isChange).length} changes</p>',
    'const p = <p>{subject.comparison.changes.length.toLocaleString()} changes</p>',
  ]) {
    assert.ok(flagged(code) > 0, code)
  }
})

test('reading those fields, or comparing a digest with something else, is not', () => {
  for (const code of [
    'const digest = document.provenance.definitionDigest',
    // Staleness: a result's digest against the working tree's, not two extractions against each other.
    'side.definitionDigest !== identity.definitionDigest',
    'await engine.pair(before, after)',
    'show(before.provenance.definition)',
    'const {presentation, ...props} = options',
    // Counting what's listed, for display, isn't deciding whether anything changed.
    'label(comparison.changes.length)',
    'await engine.review(comparison)',
    // Choosing changes, or counting other lists, isn't counting the comparison's changes.
    'const added = comparison.changes.filter(change => change.status === "added")',
    'label(comparison.changes.filter(isChange).length)',
    'say(`${rows.filter(isChange).length} rows`)',
    'const n = steps.filter(step => step.changes.length).length',
    'const p = <p>{review.reviewable.toLocaleString()} changes</p>',
  ]) {
    assert.equal(flagged(code), 0, code)
  }
})
