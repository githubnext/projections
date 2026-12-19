// The graph renderers' scenarios as the kit lays them out, which the layout tests (layout*.test.mjs) check.
import {readFile} from 'node:fs/promises'

/** The renderers' packages, whose scenarios and fixtures the tests read. */
export const renderers = new URL('../../', import.meta.url)
const rendererOptions = {
  graph: {},
  'graph-horizontal': {orientation: 'horizontal'},
  dag: {},
  architecture: {compound: true},
  infrastructure: {compound: ['module', 'resource-group', 'resource']},
}

/**
 * Every revision of every graph, DAG, architecture and infrastructure scenario, as the renderers lay it out.
 * Dependency graph scenarios are left out: that presentation lays out its own collapsed view of the
 * document, and the graph renderer's tests check it.
 */
export async function scenarioGraphs() {
  const graphs = []
  for (const bundle of ['graph']) {
    const directory = new URL(`${bundle}/`, renderers)
    const {scenarios} = JSON.parse(await readFile(new URL('scenarios.json', directory), 'utf8'))
    const load = async value => (typeof value === 'string' ? JSON.parse(await readFile(new URL(value, directory), 'utf8')) : value)
    for (const scenario of scenarios) {
      const renderer = scenario.renderer ?? bundle
      if (renderer === 'dependencies') continue
      for (const side of ['before', 'after', 'extraction']) {
        if (!scenario[side]) continue
        const revision = await load(scenario[side])
        const junctions =
          side === 'extraction' && revision.schema === 'dag/v0' && revision.entities.every(node => ['job', 'trigger'].includes(node.kind))
        graphs.push({
          name: `${bundle}/${scenario.id} ${side}`,
          scenario,
          renderer,
          extraction: revision,
          options: {...rendererOptions[renderer], junctions},
        })
      }
    }
  }
  return graphs
}
