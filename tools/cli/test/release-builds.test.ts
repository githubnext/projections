import assert from 'node:assert/strict'
import {readdirSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import test from 'node:test'
import {arrayOf, isString, optional, recordOf, shape} from '../src/lib/guards.ts'
import {readJson, readText} from '../src/lib/repo.ts'

// The release proof and the npm publish build the npm packages (`@githubnext/projections-sdk` and
// `@githubnext/projections-prisma`) from a fresh `npm ci --ignore-scripts`, one workspace at a time from a list in each
// workflow, so a workspace must come after every workspace its build reads.
// v0.7.0-rc.2 failed when the kit came to depend on `@githubnext/projections-machine`, which neither list built.
const root = fileURLToPath(new URL('../../../', import.meta.url))
const workflows = ['.github/workflows/release-proof.yml', '.github/workflows/publish-npm.yml']
const isManifest = shape({
  name: optional(isString),
  workspaces: optional(arrayOf(isString)),
  dependencies: optional(recordOf(isString)),
  peerDependencies: optional(recordOf(isString)),
})

function buildList(workflow: string): string[] {
  const text = readText(root, workflow) ?? ''
  const lists = [...text.matchAll(/^\s*for workspace in ([^;]+); do\n\s*npm run build --workspace "\$workspace"$/gmu)]
  assert.equal(lists.length, 1, `${workflow} builds the package from one workspace list`)
  return lists[0]?.[1]?.trim().split(/\s+/u) ?? []
}

/** Each workspace's location by package name, with `dir/*` globs expanded to the folders under `dir` with a manifest. */
function workspaceLocations(): Map<string, string> {
  const locations = new Map<string, string>()
  const workspaces = readJson(root, 'package.json', isManifest)?.workspaces ?? []
  const expanded = workspaces.flatMap(workspace =>
    workspace.endsWith('/*')
      ? readdirSync(`${root}${workspace.slice(0, -2)}`).map(folder => `${workspace.slice(0, -1)}${folder}`)
      : [workspace],
  )
  for (const workspace of expanded) {
    const name = readJson(root, `${workspace}/package.json`, isManifest)?.name
    if (name) locations.set(name, workspace)
  }
  return locations
}

/** The workspaces a workspace's published code imports: its dependencies and peers in this repository. */
function internalDependencies(workspace: string, locations: ReadonlyMap<string, string>): string[] {
  const manifest = readJson(root, `${workspace}/package.json`, isManifest)
  const names = [...Object.keys(manifest?.dependencies ?? {}), ...Object.keys(manifest?.peerDependencies ?? {})]
  return names.flatMap(name => {
    const location = locations.get(name)
    return location ? [location] : []
  })
}

test('the release builds every workspace the npm packages read before the workspace that reads it', () => {
  const locations = workspaceLocations()
  assert.equal(locations.get('@githubnext/projections-renderer-kit'), 'packages/renderers/kit')
  const [proof = [], publish = []] = workflows.map(buildList)
  assert.deepEqual(publish, proof, 'npm publishes the package built as the release proof built it')
  for (const npmPackage of ['packages/sdk', 'packages/extractors/prisma-typescript']) {
    assert.ok(proof.includes(npmPackage), `the release builds ${npmPackage}`)
  }
  for (const [index, workspace] of proof.entries()) {
    for (const dependency of internalDependencies(workspace, locations)) {
      const at = proof.indexOf(dependency)
      assert.ok(at >= 0 && at < index, `${workspace} reads ${dependency}, so the build list builds ${dependency} before it`)
    }
  }
})
