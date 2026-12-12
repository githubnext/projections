// The build dependencies no manifest declares, for the CI plan (ci-facts.ts): an npm workspace's `build` script, and
// the scripts it runs, compiling a crate (`cargo build -p <crate>`) or running another package's build script
// (packages/engine/js builds the default comparator; packages/comparators/runtime/js the rules interpreter).
import {existsSync} from 'node:fs'
import {join, posix} from 'node:path'
import {findUnit, hasScripts, ownerOf, type Unit} from './packages.ts'
import {readJson, readText} from './repo.ts'
import {firstGroups} from './guards.ts'

const scriptPath = /\.(?:[cm]?js|ts)$/u

/** Script files a script's text names: `node scripts/x.mjs`, `new URL('../x.mjs', import.meta.url)`, 'packages/…'. */
function scriptsNamed(root: string, text: string, from: string, directory: string): string[] {
  const named = firstGroups(text, /(?:^|[\s'"\x60(])((?:\.{1,2}\/|packages\/|tools\/|scripts\/)[\w./-]+)/gu)
  return named
    .flatMap(path =>
      scriptPath.test(path) ? [posix.normalize(posix.join(path.startsWith('.') ? from : directory, path)), posix.normalize(path)] : [],
    )
    .filter(path => !path.startsWith('..') && existsSync(join(root, path)))
}

/** The crates and workspaces a workspace's build compiles or builds, besides its manifest dependencies. */
export function buildDependencies(root: string, units: readonly Unit[], unit: Unit): string[] {
  const build = readJson(root, `${unit.path}/package.json`, hasScripts)?.scripts?.build ?? ''
  const found = new Set<string>()
  const seen = new Set<string>()
  const queue = scriptsNamed(root, build, unit.path, unit.path)
  for (let file = queue.shift(); file !== undefined; file = queue.shift()) {
    if (seen.has(file)) continue
    seen.add(file)
    const owner = ownerOf(units, file)
    if (owner && owner.path !== unit.path) found.add(owner.path)
    const text = readText(root, file) ?? ''
    for (const name of firstGroups(text, /(?:-p|--package)['",\s]+([\w-]+)/gu)) {
      const crate = findUnit(units, name)
      if (crate?.kinds.includes('crate') && crate.path !== unit.path) found.add(crate.path)
    }
    queue.push(...scriptsNamed(root, text, posix.dirname(file), '.'))
  }
  return [...found].toSorted()
}

/** The units with their build dependencies added to `dependsOn`. */
export function withBuildDependencies(root: string, units: readonly Unit[]): Unit[] {
  return units.map(unit =>
    unit.kinds.includes('npm')
      ? {...unit, dependsOn: [...new Set([...unit.dependsOn, ...buildDependencies(root, units, unit)])].toSorted()}
      : unit,
  )
}
