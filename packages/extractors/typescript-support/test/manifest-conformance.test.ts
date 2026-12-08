// The cases in conformance/manifest.json, run against the helper's own functions. The Rust statement of the same rules
// (src/manifest, which `projections explore` calls) runs them too, so neither can change a rule without the other.

import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {test} from 'node:test'
import {branches, labelled} from '../src/typescript/conditions.ts'
import {codeTargets, mappings} from '../src/typescript/manifest.ts'
import {exposed, patternMatch} from '../src/typescript/patterns.ts'
import {inRange, typesVersionTargets} from '../src/typescript/versions.ts'

interface Corpus {
  exports: {
    cases: {
      name: string
      manifest: Record<string, unknown>
      subpaths: {subpath: string; branches: {conditions: string[]; targets: string[]}[]}[]
    }[]
  }
  labels: {
    cases: {
      name: string
      subpath: string
      surfaces: {conditions: string[]; sources: string[]}[]
      entries: {label: string; sources: string[]}[]
    }[]
  }
  ranges: {cases: {range: string; version: string; matches: boolean}[]}
  typesVersions: {cases: {name: string; manifest: Record<string, unknown>; version: string; subpath: string; targets: string[]}[]}
  patterns: {cases: {name: string; subpath: string; pattern: string; files: string[]; exposed: [string, string][]}[]}
}

/** Whether a parsed corpus has every section, each with its cases; the cases' shapes are the corpus's own contract. */
function isCorpus(value: unknown): value is Corpus {
  const sections = ['exports', 'labels', 'ranges', 'typesVersions', 'patterns']
  return (
    typeof value === 'object' &&
    value !== null &&
    sections.every(section => {
      const found: unknown = Reflect.get(value, section)
      return typeof found === 'object' && found !== null && Array.isArray(Reflect.get(found, 'cases'))
    })
  )
}

const parsed: unknown = JSON.parse(readFileSync(new URL('../conformance/manifest.json', import.meta.url), 'utf8'))
assert.ok(isCorpus(parsed), 'conformance/manifest.json has every section')
const corpus = parsed

/**
 * A manifest's subpaths as `addPackage` reads them: those not excluded with `null`, each with the code targets of its
 * branches, merged by conditions in the order first reached.
 */
function declared(manifest: Record<string, unknown>) {
  return mappings(manifest)
    .filter(([, value]) => value !== null)
    .map(([subpath, value]) => {
      const merged = new Map<string, {conditions: string[]; targets: string[]}>()
      for (const {conditions, targets} of branches(value)) {
        const key = JSON.stringify(conditions)
        merged.set(key, {conditions, targets: [...(merged.get(key)?.targets ?? []), ...targets]})
      }
      return {subpath, branches: [...merged.values()].map(({conditions, targets}) => ({conditions, targets: codeTargets(targets)}))}
    })
}

for (const {name, manifest, subpaths} of corpus.exports.cases) {
  test(`exports: ${name}`, () => assert.deepEqual(declared(manifest), subpaths))
}

for (const {name, subpath, surfaces, entries} of corpus.labels.cases) {
  test(`labels: ${name}`, () => {
    const found = labelled(
      subpath,
      surfaces.map(({conditions, sources}) => ({conditions, sources: new Set(sources)})),
    ).map(([label, sources]) => ({label, sources: [...sources]}))
    assert.deepEqual(found, entries)
  })
}

test('ranges', () => {
  for (const {range, version, matches} of corpus.ranges.cases) assert.equal(inRange(range, version), matches, `${range} at ${version}`)
})

for (const {name, manifest, version, subpath, targets} of corpus.typesVersions.cases) {
  test(`typesVersions: ${name}`, () => assert.deepEqual(typesVersionTargets(manifest, subpath, version), targets))
}

for (const {name, subpath, pattern, files, exposed: expected} of corpus.patterns.cases) {
  test(`patterns: ${name}`, () => {
    const [head = '', tail = ''] = subpath.split('*')
    const found = files.flatMap(file => {
      const star = patternMatch(pattern, file)
      return star !== undefined && exposed(pattern, file) ? [[`${head}${star}${tail}`, file]] : []
    })
    assert.deepEqual(found, expected)
  })
}
