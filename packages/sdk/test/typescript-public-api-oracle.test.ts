import assert from 'node:assert/strict'
import path from 'node:path'
import test from 'node:test'
import type {Extraction} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {BASE, CATALOGUE, ENTRYPOINTS, mutated, type Mutation} from './typescript-public-api/catalogue.ts'
import {described, generateConsumer, Revision, verdict, type Verdict} from './typescript-public-api/oracle.ts'
import {extractAt, scratch, writePackage} from './typescript-public-api/package.ts'

/** One revision of the package: where it's written, its extraction, and its type-checker for consumers. */
interface Side {
  readonly extraction: Extraction
  readonly revision: Revision
}

async function side(root: string, files: Record<string, string>): Promise<Side> {
  const written = writePackage(root, files)
  return {extraction: await extractAt(root, written, {entrypoints: ENTRYPOINTS}), revision: new Revision(root, ENTRYPOINTS)}
}

const breaking = (result: Verdict) => Object.values(result.levels).filter(level => level === 'breaking').length
const classified = (result: Verdict) => Object.values(result.levels).some(level => level === 'breaking' || level === 'unknown')

test('whenever the compiler says a consumer breaks, api-compatibility says so', async t => {
  const root = scratch(t, 'oracle-')
  const before = await side(path.join(root, 'before'), BASE)
  // One consumer per entry point, each its own program: a program importing every entry point sees what one alone lacks.
  const consumers = Object.keys(ENTRYPOINTS).map(subpath => generateConsumer(before.revision, subpath))
  assert.match(consumers[0] ?? '', /new Client\(/u, 'the generated consumer constructs the classes')
  assert.match(consumers[0] ?? '', /= parse\(/u, 'the generated consumer calls the functions')

  for (const [index, mutation] of CATALOGUE.entries()) {
    await t.test(mutation.name, async () => {
      const after = await side(path.join(root, `after-${index}`), mutated(BASE, mutation))
      const result = await verdict(before.extraction, after.extraction)
      const broken = consumers.flatMap(consumer => after.revision.errors(consumer))
      if (mutation.probe !== undefined) {
        probes(mutation, mutation.probe, before, after)
        if (mutation.generated !== false) assert.ok(broken.length, `The generated consumer should break, as the probe does`)
        assert.ok(result.changed > 0, 'A change that breaks a consumer shows as no change')
        assert.ok(classified(result), `A change that breaks a consumer is classified ${JSON.stringify(result.levels)}`)
      } else {
        controls(mutation, before, after)
        assert.equal(broken.length, 0, `The control breaks the generated consumer:\n${described(broken)}`)
        assert.equal(breaking(result), 0, `A compatible control is classified breaking: ${JSON.stringify(result.levels)}`)
        if (mutation.unchanged) assert.equal(result.changed, 0, `The control changes the extraction: ${JSON.stringify(result.levels)}`)
      }
    })
  }
})

/** The probe compiles before and fails after: the mutation breaks, and the suite exercised it. */
function probes(mutation: Mutation, probe: string, before: Side, after: Side): void {
  const old = before.revision.errors(probe)
  assert.equal(old.length, 0, `${mutation.name}: the probe doesn't compile before:\n${described(old)}`)
  assert.ok(after.revision.errors(probe).length, `${mutation.name}: the probe still compiles after, so it doesn't show a break`)
}

/** The control's usages compile on both sides. */
function controls(mutation: Mutation, before: Side, after: Side): void {
  const usages = mutation.usages ?? ''
  for (const [name, revision] of [
    ['before', before.revision],
    ['after', after.revision],
  ] as const) {
    const errors = revision.errors(usages)
    assert.equal(errors.length, 0, `${mutation.name}: the usages don't compile ${name}:\n${described(errors)}`)
  }
}
