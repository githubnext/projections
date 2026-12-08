// The fixtures workbench over every built-in renderer package: each
// `packages/renderers/<package>/scenarios.json` and each built bundle (any workspace
// package with "projections": {"renderer": ...}), so rebuilding a renderer
// reloads it in place.
import {existsSync, readFileSync, readdirSync} from 'node:fs'
import {join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

const renderers = fileURLToPath(new URL('../../', import.meta.url))
/** The native CLI of this workspace. */
export const cli = resolve(renderers, `../cli/dist/projections${process.platform === 'win32' ? '.exe' : ''}`)

/**
 * Scenarios too large for the specs that lay out every scenario many times over: a graph past the renderer's entity
 * cap (the kit's `graphEntityLimit`), whose every layout takes seconds.
 */
export const stressScenarios = new Set(['graph/large-workspace'])

/** The scenarios files and built bundles of the renderer packages under `root` (this `packages/renderers` by default). */
export function inspectorArguments(root = renderers) {
  const fixtures = [],
    bundles = [],
    unbuilt = []
  for (const entry of readdirSync(root, {withFileTypes: true})
    .filter(item => item.isDirectory())
    .toSorted((a, b) => (a.name < b.name ? -1 : 1))) {
    const directory = join(root, entry.name)
    if (existsSync(join(directory, 'scenarios.json'))) fixtures.push(join(directory, 'scenarios.json'))
    if (!existsSync(join(directory, 'package.json'))) continue
    const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8'))
    const bundle = manifest.projections?.renderer
    if (typeof bundle !== 'string') continue
    if (existsSync(join(directory, bundle, 'renderer.json'))) bundles.push(join(directory, bundle))
    else unbuilt.push(manifest.name)
  }
  return {fixtures, bundles, unbuilt}
}
