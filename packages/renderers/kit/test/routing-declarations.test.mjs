import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {layoutGraph} from '../dist/index.js'
import {passes} from '../dist/layout/routing/pipeline.js'
import {sizedNodes} from './engine.mjs'
import {auditPasses} from './routing-states.mjs'

const renderers = new URL('../../', import.meta.url)
const rendererOptions = {
  graph: {},
  'graph-horizontal': {orientation: 'horizontal'},
  dag: {},
  dependencies: {},
  architecture: {compound: true},
  infrastructure: {compound: ['module', 'resource-group', 'resource']},
}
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
  })
  // The audit saw the passes at work: every graph builds routes, and separates or untangles some.
  assert.ok(writes.build?.has('route') && writes.separate?.has('run') && writes.untangle?.has('end'))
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
