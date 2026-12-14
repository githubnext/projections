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
function comparison({
  before = [],
  after = [],
  links = [],
  changes = [],
  relationships = {before: links, after: links},
  entities = {before, after},
}) {
  const extraction = side => ({schema: 'graph/v0', entities: entities[side], relationships: relationships[side]})
  return {
    format: 'projections.comparison',
    before: {extraction: extraction('before')},
    after: {extraction: extraction('after')},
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
  assert.match(output, /n0\["Old name → New name<br\/>id: old → new"\]:::modified/u)
  // The variation isn't drawn, and the old ID isn't counted again among the unchanged.
  assert.doesNotMatch(output, /steady/u)
  assert.match(output, /rest\["1 unchanged"\]:::folded/u)
})

test('a renamed relationship is one arrow, and one to a renamed entity leads to its successor', () => {
  const [a, b, c] = [entity('a'), entity('b'), entity('c')]
  const output = draw(
    comparison({
      before: [a, b, entity('old', 'Old')],
      after: [a, b, entity('new', 'New')],
      links: [],
      changes: [
        {id: 'new', before: ['old'], after: ['new'], status: 'unchanged', correspondence: 'declared'},
        {id: 'a=>b', before: ['a->b'], after: ['a=>b'], status: 'unchanged', correspondence: 'declared'},
        {id: 'c->old', before: ['c->old'], after: [], status: 'removed'},
      ],
      relationships: {before: [link('a', 'b'), link('c', 'old')], after: [{...link('a', 'b'), id: 'a=>b'}]},
      entities: {before: [a, b, c, entity('old', 'Old')], after: [a, b, c, entity('new', 'New')]},
    }),
  )
  assert.equal(output.match(/ --> /gu)?.length, 1)
  assert.doesNotMatch(output, /"Old"/u)
  assert.match(output, /n\d+ -\.-> n0/u)
})

test('a modification lists a changed kind and a retargeted end', () => {
  const [a, b, c] = [entity('a'), entity('b'), entity('c')]
  const output = draw(
    comparison({
      changes: [
        {id: 'a', before: ['a'], after: ['a'], status: 'modified', correspondence: 'exact'},
        {id: 'link', before: ['link'], after: ['link'], status: 'modified', correspondence: 'exact'},
      ],
      relationships: {before: [{...link('a', 'b'), id: 'link'}], after: [{...link('a', 'c'), id: 'link'}]},
      entities: {before: [a, b, c], after: [{...a, kind: 'service'}, b, c]},
    }),
  )
  assert.match(output, /"a<br\/>kind: node → service"\]:::modified/u)
  assert.match(output, /-- "to: b → c" -->/u)
})

test('counts a changed relationship it couldn’t draw, and stays quick with a busy hub', () => {
  const ends = Array.from({length: 26}, (_, index) => entity(`e${index}`))
  const pairs = Array.from({length: 13}, (_, index) => ({...link(`e${index * 2}`, `e${index * 2 + 1}`), id: `r${index}`}))
  const output = draw(
    comparison({
      changes: pairs.map(({id}) => ({id, before: [], after: [id], status: 'added'})),
      relationships: {before: [], after: pairs},
      entities: {before: ends, after: ends},
    }),
  )
  assert.equal(output.match(/ ==> /gu)?.length, 11)
  assert.match(output, /more\["2 more changed"\]:::folded/u)

  const leaves = Array.from({length: 5000}, (_, index) => entity(`leaf${index}`))
  const spokes = leaves.map(leaf => link('hub', leaf.id))
  const start = performance.now()
  const busy = draw(
    comparison({
      changes: [...leaves, ...spokes].map(({id}) => ({id, before: [], after: [id], status: 'added'})),
      relationships: {before: [], after: spokes},
      entities: {before: [entity('hub')], after: [entity('hub'), ...leaves]},
    }),
  )
  assert.ok(performance.now() - start < 5000)
  assert.match(busy, /more\["9976 more changed"\]:::folded/u)
})

test('a merge names what it merged, and a rename that keeps its label names its IDs', () => {
  const output = draw(
    comparison({
      before: [entity('a', 'A'), entity('b', 'B'), entity('x', 'Same')],
      after: [entity('ab', 'AB'), entity('y', 'Same')],
      changes: [
        {id: 'ab', before: ['a', 'b'], after: ['ab'], status: 'unchanged', correspondence: 'merge'},
        {id: 'y', before: ['x'], after: ['y'], status: 'unchanged', correspondence: 'declared'},
      ],
    }),
  )
  assert.match(output, /\["A, B → AB<br\/>id: a, b → ab"\]:::modified/u)
  assert.match(output, /\["Same<br\/>id: x → y"\]:::modified/u)
})

test('a relationship moved between ends with the same label names their IDs', () => {
  const [a, b, c] = [entity('a'), entity('b', 'Twin'), entity('c', 'Twin')]
  const output = draw(
    comparison({
      changes: [{id: 'link', before: ['link'], after: ['link'], status: 'modified', correspondence: 'exact'}],
      relationships: {before: [{...link('a', 'b'), id: 'link'}], after: [{...link('a', 'c'), id: 'link'}]},
      entities: {before: [a, b, c], after: [a, b, c]},
    }),
  )
  assert.match(output, /-- "to: b → c" -->/u)
})

test('a relationship moved to one half of a split still says it moved', () => {
  const [x, a, b, c] = [entity('x'), entity('a', 'A'), entity('b', 'B'), entity('c', 'C')]
  const output = draw(
    comparison({
      changes: [
        {id: 'b', before: ['a'], after: ['b', 'c'], status: 'unchanged', correspondence: 'split'},
        {id: 'link', before: ['link'], after: ['link'], status: 'modified', correspondence: 'exact'},
      ],
      relationships: {before: [{...link('x', 'a'), id: 'link'}], after: [{...link('x', 'b'), id: 'link'}]},
      entities: {before: [x, a], after: [x, b, c]},
    }),
  )
  assert.match(output, /-- "to: A → B" -->/u)
})

test('refuses a document that isn’t a comparison', () => {
  assert.throws(() => draw({format: 'projections.extraction'}), /Expected a projections\.comparison document/u)
})
