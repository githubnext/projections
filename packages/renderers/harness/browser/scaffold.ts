import {writeFileSync} from 'node:fs'
import {join} from 'node:path'
import type {Entity, Extraction} from '@githubnext/projections-schemas'

/**
 * The projection `projections init` scaffolds (its starter extractor, extract.mjs, and the built-in graph renderer), as
 * it reads a small repository: six top-level directories and the files each holds. In the working tree one directory
 * has a file more than at HEAD, so `projections check` runs both its scenarios, the working tree alone and HEAD → the
 * working tree, as it does for a new projection.
 */
const directories = {api: 4, docs: 3, lib: 6, scripts: 2, src: 9, test: 5}

export function scaffoldExtraction(revision: 'head' | 'working-tree'): Extraction {
  const entities: Entity[] = Object.entries(directories).map(([name, files]) => ({
    id: `directory:${name}`,
    kind: 'directory',
    label: name,
    data: {files: revision === 'working-tree' && name === 'src' ? files + 1 : files},
    evidence: [{kind: 'file', source: name}],
  }))
  return {protocolVersion: 0, schema: 'graph/v0', entities, relationships: []}
}

/** A scenarios file of the scaffold's two scenarios (`scaffold/compared` and `scaffold/now`), written in `directory`. */
export function scaffoldScenarios(directory: string): string {
  const scenarios = [
    {
      id: 'compared',
      title: 'Init scaffold, HEAD → working tree',
      renderer: 'graph',
      before: scaffoldExtraction('head'),
      after: scaffoldExtraction('working-tree'),
    },
    {id: 'now', title: 'Init scaffold, working tree', renderer: 'graph', extraction: scaffoldExtraction('working-tree')},
  ]
  const file = join(directory, 'scaffold.scenarios.json')
  writeFileSync(file, JSON.stringify({format: 'projections.scenarios', version: 0, title: 'Init scaffold', scenarios}))
  return file
}
