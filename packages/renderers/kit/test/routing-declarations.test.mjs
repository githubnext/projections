import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFile, readdir} from 'node:fs/promises'
import {layoutGraph} from '../dist/index.js'
import {passes} from '../dist/layout/routing/pipeline.js'
import {sizedNodes} from './engine.mjs'
import {build} from '../dist/layout/routing/build.js'
import {replan} from '../dist/layout/routing/segment.js'
import {auditPasses, routingInput, runPass, stateBefore} from './routing-states.mjs'

const renderers = new URL('../../', import.meta.url)
const rendererOptions = {
  graph: {},
  'graph-horizontal': {orientation: 'horizontal'},
  dag: {},
  dependencies: {},
  architecture: {compound: true},
  infrastructure: {compound: ['module', 'resource-group', 'resource']},
}
/**
 * The modules that touch a segment's whole plan or drawn route: segment.ts holds them, build.ts keeps each drawing,
 * pipeline.ts checks drawings are current, and converge.ts and unhide.ts put back the one a rejected move replaced.
 */
const WHOLE_READS = ['segment.ts', 'build.ts', 'pipeline.ts', 'converge.ts', 'unhide.ts']
/** Too large to lay out in a unit test: its routing alone walks hundreds of millions of samples. */
const stress = new Set(['large-workspace'])

/** Every graph the graph renderers' scenarios lay out (each revision), and the kit's own fixtures. */
async function graphs() {
  const directory = new URL('graph/', renderers)
  const {scenarios} = JSON.parse(await readFile(new URL('scenarios.json', directory), 'utf8'))
  const load = async value => (typeof value === 'string' ? JSON.parse(await readFile(new URL(value, directory), 'utf8')) : value)
  const found = []
  for (const scenario of scenarios) {
    if (stress.has(scenario.id)) continue
    const options = rendererOptions[scenario.renderer ?? 'graph'] ?? {}
    for (const value of [scenario.before, scenario.after, scenario.extraction]) {
      if (value) found.push({name: scenario.id, revision: await load(value), options})
    }
  }
  for (const name of ['fan-in-trunks', 'in-line-trunks']) {
    found.push({name, revision: JSON.parse(await readFile(new URL(`fixtures/${name}.json`, import.meta.url), 'utf8')), options: {}})
  }
  return found
}

/** Two routes drawn differently, from neighbouring cards to neighbouring targets: put on one course, one hides the other. */
const hiding = () =>
  routingInput({a: [-100, 0, 100, 40], b: [60, 0, 100, 40], ta: [300, 300, 100, 40], tb: [460, 300, 100, 40]}, [
    ['a', 'ta', 'removed'],
    ['b', 'tb', 'added'],
  ])

test('every pass reads and writes only the segment fields it declares, and leaves no stale drawing', async () => {
  const {reads, writes} = await auditPasses(async () => {
    for (const {name, revision, options} of await graphs()) {
      // Renamed, so each lays out here rather than coming from the recent layouts other tests left.
      const renamed = id => `declared:${name}:${id}`
      const entities = revision.entities.map(node => ({...node, id: renamed(node.id)}))
      const relationships = (revision.relationships ?? []).map(row => ({
        ...row,
        id: renamed(row.id),
        from: renamed(row.from),
        to: renamed(row.to),
      }))
      await layoutGraph(await sizedNodes(entities), relationships, options)
    }
    // No scenario lays out routes drawn differently on one course, so unhide is audited moving one off another.
    const ctx = stateBefore(hiding(), 'unhide')
    for (const segment of ctx.state.all()) {
      replan(segment, {run: 125.5})
      build(ctx, segment)
    }
    runPass(ctx, 'unhide')
  })
  // The audit saw the passes at work: every graph builds routes, separates or untangles some, and unhide moves one.
  assert.ok(writes.build?.has('route') && writes.separate?.has('run') && writes.untangle?.has('end'))
  assert.ok(writes.unhide?.has('run') && writes.unhide.has('route'))
  for (const [name, pass] of Object.entries(passes)) {
    assert.deepEqual(
      [...(writes[name] ?? [])].filter(field => !pass.writes.includes(field)),
      [],
      `${name} writes undeclared fields`,
    )
    assert.deepEqual(
      [...(reads[name] ?? [])].filter(field => !pass.reads.includes(field)),
      [],
      `${name} reads undeclared fields`,
    )
  }
})

test('drawing a route reads where its plan says it leaves', async () => {
  // Two routes out of one card: neither slides, so each is drawn from its plan's start.
  const input = routingInput({a: [0, 0, 100, 40], t: [150, 200, 100, 40], u: [-150, 200, 100, 40]}, [
    ['a', 't'],
    ['a', 'u'],
  ])
  const {reads} = await auditPasses(async () => runPass(stateBefore(input, 'build'), 'build'))
  assert.ok(reads.build.has('start'))
})

/**
 * Routing reads a segment's plan and drawn route through its fields (the getters `auditPasses` watches), so the audit
 * sees every read. Only the modules that keep or put back a whole plan or drawn route touch one directly.
 */
test('only the modules that keep or put back a plan or drawn route touch one whole', async () => {
  const directory = new URL('../src/layout/routing/', import.meta.url)
  const keepers = new Set(WHOLE_READS)
  const touching = []
  for (const name of await readdir(directory)) {
    const source = await readFile(new URL(name, directory), 'utf8')
    if (/\b(?:segment|other|member)\.(?:plan|drawn)\b/u.test(source) && !keepers.has(name)) touching.push(name)
  }
  assert.deepEqual(touching, [])
})
