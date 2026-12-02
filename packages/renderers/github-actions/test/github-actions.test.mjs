import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {createNativeEngine} from '@githubnext/projections-engine/native'
import {comparisonModel, extractionModel, stepEmphasis} from '@githubnext/projections-renderer-kit'
import {summaryCountText} from '@githubnext/projections-renderer-sdk/presentation'
import {matrixView} from '../node_modules/.cache/test/grid.js'
import {entries, jobData, mergeOrder} from '../node_modules/.cache/test/model.js'
import {workflowFacts} from '../node_modules/.cache/test/summary.js'
import {JobCard} from '../node_modules/.cache/test/job.js'
import {TriggerCard} from '../node_modules/.cache/test/trigger.js'

const engine = createNativeEngine()
const fixture = name =>
  JSON.parse(readFileSync(new URL(`../../../extractors/github-actions-jobs/tests/fixtures/${name}.expected.json`, import.meta.url), 'utf8'))
const entity = (extraction, id) => extraction.entities.find(item => item.id === id)
const job = (extraction, id) => jobData(entity(extraction, `job:${id}`))
const texts = axis => axis?.values.map(value => `${value.text}:${value.mark}`)

test('lists merge in After order, keeping what only Before had after its neighbour', () => {
  assert.deepEqual(mergeOrder(['a', 'b', 'c'], ['a', 'c', 'd']), ['a', 'b', 'c', 'd'])
  const marked = entries(
    [
      {key: 'push', text: '1'},
      {key: 'schedule', text: '1'},
    ],
    [
      {key: 'push', text: '2'},
      {key: 'pull_request', text: '1'},
    ],
    'diff',
  )
  assert.deepEqual(
    marked.map(entry => `${entry.key}:${entry.mark}`),
    ['push:modified', 'schedule:removed', 'pull_request:added'],
  )
  assert.deepEqual(
    entries([{key: 'a', text: 'old'}], [{key: 'a', text: 'new'}], 'before').map(entry => entry.text),
    ['old'],
  )
})

test('a two-dimensional matrix is a grid of named runs, its runner down the rows', () => {
  const build = job(fixture('matrix/after'), 'build')
  const view = matrixView(build, build, 'after')
  assert.equal(view.kind, 'grid')
  assert.equal(view.rows.key, 'os')
  assert.equal(view.rows.runner, true)
  assert.equal(view.columns.key, 'compiler')
  assert.equal(view.panels.length, 1)
  // Each run's row and column say all that tells it apart: its cell says nothing more.
  assert.deepEqual(
    view.panels[0].rows.map(row => row.cells.map(item => item.cell.label)),
    [
      ['', ''],
      ['', ''],
      ['', ''],
    ],
  )
  assert.equal(view.panels[0].rows[1].cells[0].cell.name, 'Build on macos-15 for 10.0 TransparentCompiler')
  // The runner is the row: no cell repeats it.
  assert.equal(view.panels[0].rows[0].cells[0].cell.runner, undefined)
  assert.deepEqual(
    view.constants.map(entry => `${entry.key}=${entry.text}`),
    ['label=10.0', 'runtime=10.x'],
  )
  assert.deepEqual(
    view.policy.map(entry => entry.text),
    ['fail-fast off'],
  )
  assert.deepEqual(view.count, {after: 6})
})

test('a dimension that drops values reads as columns leaving, in every grid', () => {
  const before = job(fixture('matrix/before'), 'build')
  const after = job(fixture('matrix/after'), 'build')
  const view = matrixView(before, after, 'diff')
  assert.equal(view.rows.key, 'os')
  // runtime had three values, compiler two: runtime goes across, compiler makes a grid each.
  assert.equal(view.columns.key, 'runtime')
  assert.deepEqual(texts(view.columns), ['8.x:removed', '9.x:removed', '10.x:unchanged'])
  assert.equal(view.panels.length, 2)
  const marks = view.panels[0].rows.map(row => row.cells.map(item => item.cell.mark))
  assert.deepEqual(marks, [
    ['removed', 'removed', 'unchanged'],
    ['removed', 'removed', 'unchanged'],
    ['removed', 'removed', 'unchanged'],
  ])
  assert.equal(view.panels[0].rows[0].cells[0].cell.label, '8.0')
  assert.deepEqual(view.count, {before: 18, after: 6})
  // label was a run's own before and every run's now: not new.
  assert.equal(view.constants.find(entry => entry.key === 'label').mark, 'unchanged')
  // Each pane lays out only its own revision, as it would with nothing to compare: After has one runtime, so its
  // grid goes across compilers.
  assert.deepEqual(texts(matrixView(before, after, 'after').columns), ['TransparentCompiler:unchanged', 'BackgroundCompiler:unchanged'])
  assert.equal(matrixView(before, after, 'before').columns.values.length, 3)
})

test('a dimension added makes the old runs a column of their own, and excluded runs leave gaps', () => {
  const before = job(fixture('pipeline/before'), 'test')
  const after = job(fixture('pipeline/after'), 'test')
  const view = matrixView(before, after, 'diff')
  assert.equal(view.rows.key, 'shard')
  assert.deepEqual(texts(view.columns), ['—:removed', '20:added', '22:added'])
  const lastRow = view.panels[0].rows[3].cells.map(item => item.cell)
  assert.equal(lastRow[0].mark, 'removed')
  // shard 4 on node 20 is excluded.
  assert.equal(lastRow[1], null)
  assert.equal(lastRow[2].label, '')
})

test('a matrix only a run can know stays an expression, never guessed', () => {
  const build = job(fixture('pipeline/after'), 'build')
  const view = matrixView(build, build, 'after')
  assert.equal(view.kind, 'unknown')
  assert.equal(view.expression, `target: ${'$'}{{ fromJSON(needs.plan.outputs.targets) }}`)
  assert.deepEqual(view.policy, [])
})

test('cards say what starts the workflow, what each job runs on and uses, and its runs', () => {
  const extraction = fixture('matrix/after')
  const model = extractionModel(extraction)
  const props = {
    init: {mode: 'extraction', extraction},
    model,
    comparing: false,
    diff: false,
    progress: 1,
    emphasis: stepEmphasis([], 1, 0),
    selectedId: null,
    onSelect: () => undefined,
    controls: {},
  }
  const frame = {props, side: 'after', comparing: false, strength: () => 0}
  const row = id => model.entities.find(item => item.id === id)
  const trigger = renderToStaticMarkup(createElement(TriggerCard, {row: row('trigger:on'), frame}))
  assert.match(trigger, /Build and test/u)
  assert.match(trigger, /not paths/u)
  assert.match(trigger, /nightly/u)
  const build = renderToStaticMarkup(createElement(JobCard, {row: row('job:build'), frame}))
  assert.match(build, /Matrix job/u)
  assert.match(build, /40 min/u)
  assert.match(build, /each run&#x27;s os/u)
  assert.match(build, /actions\/setup-dotnet<span class="gha-quiet">@v5<\/span><span class="gha-quiet"> ×2<\/span>/u)
  assert.match(build, /6 runs/u)
  assert.match(build, /title="Build on macos-15 for 10.0 TransparentCompiler"/u)
  // The name only a run can spell is shown as its pattern, the matrix values as placeholders.
  assert.match(build, /class="gha-placeholder"[^>]*>os</u)
})

test('the summary counts the runs the matrices start', async () => {
  const before = fixture('matrix/before')
  const after = fixture('matrix/after')
  const model = comparisonModel(before, after, await engine.compare(before, after))
  const [fact] = workflowFacts({model})
  assert.equal(summaryCountText(fact.count, fact.noun), '7 runs')
  assert.deepEqual(fact.ids, ['job:build'])
  // build's matrix is known only when it runs: there is no total to give.
  assert.deepEqual(workflowFacts({model: extractionModel(fixture('pipeline/before'))}), [])
})

test('a job that gains a matrix shows every run arriving, and one that loses it every run leaving', () => {
  const build = job(fixture('matrix/after'), 'build')
  const {matrix, ...plain} = build
  assert.ok(matrix)
  const gained = matrixView(plain, build, 'diff')
  assert.deepEqual(
    gained.panels[0].rows.flatMap(row => row.cells.map(item => item.cell.mark)),
    Array.from({length: 6}, () => 'added'),
  )
  assert.deepEqual(gained.count, {after: 6})
  const lost = matrixView(build, plain, 'diff')
  assert.deepEqual(
    lost.panels[0].rows.flatMap(row => row.cells.map(item => item.cell.mark)),
    Array.from({length: 6}, () => 'removed'),
  )
  assert.equal(matrixView(build, plain, 'after'), undefined)
})

test('renamed dimensions never multiply into a vast grid: the runs are listed instead', () => {
  const matrix = prefix => ({
    dimensions: Array.from({length: 8}, (_, at) => ({key: `${prefix}${at}`, values: ['0', '1']})),
    named: [],
    runs: Array.from({length: 256}, (_, n) => ({
      values: Object.fromEntries(Array.from({length: 8}, (__, bit) => [`${prefix}${bit}`, String((n >> bit) & 1)])),
      added: false,
    })),
  })
  const declared = prefix => ({runsOn: [], services: [], actions: [], commands: 0, matrix: matrix(prefix)})
  const started = performance.now()
  const view = matrixView(declared('a'), declared('b'), 'diff')
  assert.ok(performance.now() - started < 2000, 'bounded')
  assert.equal(view.panels.length, 0)
  assert.equal(view.extra.length, 512)
})

test('runs at one place in the grid (a repeated value) are all listed instead', () => {
  const runs = ['20', '20', '22'].map(node => ({values: {node}, added: false}))
  const declared = {
    runsOn: [],
    services: [],
    actions: [],
    commands: 0,
    matrix: {dimensions: [{key: 'node', values: ['20', '20', '22']}], named: [], runs},
  }
  const view = matrixView(declared, declared, 'after')
  assert.equal(view.panels.length, 0)
  assert.equal(view.extra.length, 3)
})

test('a matrix only a run knows keeps both revisions’ expressions', () => {
  const [a, b] = ['a', 'b'].map(name => `$${'{'}{ fromJSON(${name}) }}`)
  const declared = expression => ({runsOn: [], services: [], actions: [], commands: 0, matrix: {dimensions: [], named: [], expression}})
  const view = matrixView(declared(a), declared(b), 'diff')
  assert.equal(view.kind, 'unknown')
  assert.equal(view.before, a)
  assert.equal(view.after, b)
})
