// Writes `large-workspace-before.json` and `large-workspace-after.json`: a synthetic pnpm workspace large enough that
// the dependencies presentation draws more cards than the graph canvas lays out (`graphEntityLimit`), so the canvas
// keeps its changes and hubs. Twenty apps share four internal libraries, React, TypeScript and lodash (hubs most members
// depend on), and each has thirteen packages of its own, each with a dependency of its own that itself depends on
// TypeScript. After, a new app arrives using those hubs, zod and three packages of every other app's: one added card
// whose added relationships reach across the whole graph. Every name is made up for the fixture.
//
// Which three it uses decides what the comparison costs to lay out, which every renderer check does: with the first,
// fourth and seventh, the routes converging on @acme/core took seconds to untangle at each layer gap the layout tried,
// three times as long in all as with the second, fifth and eighth, and the checks outgrew their time on CI.
//
//   node renderers/graph/fixtures/make-large-workspace.mjs
import {writeFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const libraries = ['core', 'config', 'logger', 'ui']
const app = index => `app-${String(index).padStart(2, '0')}`
const shared = {react: '18.3.1', typescript: '5.6.3', lodash: '4.17.21', zod: '3.23.8'}

function revision(after) {
  const entities = new Map()
  const relationships = []
  const member = (name, folder) =>
    entities.set(`workspace:@acme/${name}`, {
      data: {path: folder, version: '1.0.0', workspaceMember: true},
      id: `workspace:@acme/${name}`,
      kind: 'package',
      label: `@acme/${name}`,
    })
  const external = (name, version) =>
    entities.set(`package:${name}`, {data: {version}, id: `package:${name}`, kind: 'external-package', label: name})
  const declare = (from, kind, name, range, to) =>
    relationships.push({
      data: {resolved: range.replace(/^\^/u, '').replace(/^workspace:\*$/u, '1.0.0'), type: kind, version: range},
      from: `workspace:@acme/${from}`,
      id: `dependency:${JSON.stringify([`@acme/${from}`, kind, name])}`,
      kind,
      label: range,
      to,
    })
  const depend = (from, name) =>
    relationships.push({
      data: {type: 'dependencies'},
      from: `package:${from}`,
      id: `dependency:${JSON.stringify([`package:${from}`, 'dependencies', name])}`,
      kind: 'dependencies',
      to: `package:${name}`,
    })
  for (const library of libraries) member(library, `libs/${library}`)
  for (const library of libraries.filter(name => name !== 'core')) {
    declare(library, 'dependencies', '@acme/core', 'workspace:*', 'workspace:@acme/core')
  }
  const apps = after ? 21 : 20
  for (let index = 1; index <= apps; index++) {
    const name = app(index)
    member(name, `apps/${name}`)
    for (const library of libraries) declare(name, 'dependencies', `@acme/${library}`, 'workspace:*', `workspace:@acme/${library}`)
    external('react', shared.react)
    declare(name, 'dependencies', 'react', `^${shared.react}`, 'package:react')
    external('typescript', shared.typescript)
    declare(name, 'devDependencies', 'typescript', `^${shared.typescript}`, 'package:typescript')
    if (index % 3 === 0) {
      external('lodash', shared.lodash)
      declare(name, 'dependencies', 'lodash', `^${shared.lodash}`, 'package:lodash')
    }
    if (index === 21) {
      external('zod', shared.zod)
      declare(name, 'dependencies', 'zod', `^${shared.zod}`, 'package:zod')
      // It also uses three packages of every other app's, so its changes reach across the whole graph.
      for (let other = 1; other < 21; other++) {
        for (const own of [2, 5, 8]) {
          const vendor = `vendor-${String(other).padStart(2, '0')}-0${own}`
          declare(name, 'dependencies', vendor, '^1.0.0', `package:${vendor}`)
        }
      }
      continue
    }
    for (let own = 1; own <= 13; own++) {
      const vendor = `vendor-${String(index).padStart(2, '0')}-${String(own).padStart(2, '0')}`
      external(vendor, '1.0.0')
      declare(name, 'dependencies', vendor, '^1.0.0', `package:${vendor}`)
      external(`${vendor}-core`, '1.0.0')
      depend(vendor, `${vendor}-core`)
      depend(`${vendor}-core`, 'typescript')
    }
  }
  const byId = (a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
  return {
    metadata: {lockfile: 'pnpm-lock.yaml', lockfileVersion: '9.0', packageManager: 'pnpm', unresolved: []},
    protocolVersion: 0,
    schema: 'graph/v0',
    entities: [...entities.values()].toSorted(byId),
    relationships: relationships.toSorted(byId),
  }
}

for (const [side, after] of [
  ['before', false],
  ['after', true],
]) {
  writeFileSync(path.join(here, `large-workspace-${side}.json`), `${JSON.stringify(revision(after))}\n`)
}
