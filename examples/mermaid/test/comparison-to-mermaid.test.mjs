import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {fileURLToPath} from 'node:url'

const script = fileURLToPath(new URL('../comparison-to-mermaid.mjs', import.meta.url))
const fixture = fileURLToPath(new URL('fixtures/services.comparison.json', import.meta.url))
const guide = readFileSync(new URL('../../../docs/guides/mermaid.md', import.meta.url), 'utf8')

const draw = input => execFileSync(process.execPath, [script], {input: JSON.stringify(input), encoding: 'utf8'})
const block = language => guide.match(new RegExp(`^\`{3,}${language}\\n([\\s\\S]*?)^\`{3,}$`, 'mu'))?.[1]

/** A comparison of two extractions with these entities and relationships, and these changes. */
function comparison({before = [], after = [], links = [], changes = []}) {
  const extraction = entities => ({schema: 'graph/v0', entities, relationships: links})
  return {
    format: 'projections.comparison',
    before: {extraction: extraction(before)},
    after: {extraction: extraction(after)},
    comparison: {changes},
  }
}
const entity = (id, label = id, data = {}) => ({id, kind: 'node', label, data})
const link = (from, to) => ({id: `${from}->${to}`, kind: 'uses', from, to})

test('draws the guide’s example from a comparison the CLI wrote', () => {
  const output = execFileSync(process.execPath, [script, fixture], {encoding: 'utf8'})
  assert.equal(output, block('mermaid'))
  assert.match(output, /n0\["api<br\/>language: Python → Go"\]:::modified/u)
  assert.match(output, /rest\["3 unchanged"\]:::folded/u)
})

test('the guide shows the script as it is', () => {
  assert.equal(block('js'), readFileSync(script, 'utf8'))
})

test('writes label characters Mermaid would read as syntax as entity codes', () => {
  const label = 'a "quoted" #1 <b>&amp;</b> ```\nsecond'
  const output = draw(comparison({after: [entity('x', label)], changes: [{id: 'x', before: [], after: ['x'], status: 'added'}]}))
  assert.match(output, /n0\["a #34;quoted#34; #35;1 #60;b#62;#38;amp;#60;\/b#62; #96;#96;#96;<br\/>second"\]:::added/u)
  assert.doesNotMatch(output, /\x60{3}/u)
})

test('folds what is past the limit, and never drops a change silently', () => {
  const hub = entity('hub', 'hub', {version: '1'})
  const leaves = Array.from({length: 30}, (_, index) => entity(`leaf${index}`))
  const links = leaves.map(leaf => link('hub', leaf.id))
  const changes = [{id: 'hub', before: ['hub'], after: ['hub'], status: 'modified', correspondence: 'exact'}]
  const output = draw(comparison({before: [{...hub, data: {version: '0'}}, ...leaves], after: [hub, ...leaves], links, changes}))
  assert.match(output, /n0\["hub<br\/>version: 0 → 1"\]:::modified/u)
  assert.equal(output.match(/^ {2}n\d+\[/gmu)?.length, 24)
  assert.match(output, /rest\["7 unchanged"\]:::folded/u)

  const added = Array.from({length: 30}, (_, index) => entity(`new${index}`))
  const many = draw(comparison({after: added, changes: added.map(({id}) => ({id, before: [], after: [id], status: 'added'}))}))
  assert.match(many, /more\["6 more changed"\]:::folded/u)
})

test('skips expected variation and shows a rename as modified', () => {
  const output = draw(
    comparison({
      before: [entity('old', 'Old name'), entity('steady')],
      after: [entity('new', 'New name'), entity('steady')],
      changes: [
        {id: 'new', before: ['old'], after: ['new'], status: 'unchanged', correspondence: 'declared'},
        {id: 'steady', before: ['steady'], after: ['steady'], status: 'unchanged', correspondence: 'exact', varied: []},
      ],
    }),
  )
  assert.match(output, /n0\["Old name → New name"\]:::modified/u)
  // The variation isn't drawn, and the old ID isn't counted again among the unchanged.
  assert.doesNotMatch(output, /steady/u)
  assert.match(output, /rest\["1 unchanged"\]:::folded/u)
})

test('refuses a document that isn’t a comparison', () => {
  assert.throws(() => draw({format: 'projections.extraction'}), /Expected a projections\.comparison document/u)
})
