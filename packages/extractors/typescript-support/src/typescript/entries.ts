import path from 'node:path'
import {branches, labelled} from './conditions.js'
import {code, entryMaps, entryMappings, inputs, native, slash, type EntryMap, type Package, type Project} from './model.js'
import {codeTargets, mappings} from './manifest.js'
import {alternatives, isBuildOutput, layouts, patternSources, sourcesOf, type Layout} from './outputs.js'
import {patternMatches, subpathKey} from './patterns.js'
import {typesVersionTargets} from './versions.js'

function owner(project: Project, file: string): Package {
  const relative = slash(path.relative(project.root, file))
  return project.packages.find(pkg => !pkg.directory || relative.startsWith(`${pkg.directory}/`))!
}

/** A public API entry point: a package's subpath (with its conditions) and the source file it reads. */
export interface Entry {
  pkg: Package
  subpath: string
  file: string
  /** Whether a wildcard subpath (`./*`) reaches it, rather than a subpath of its own. */
  wildcard: boolean
}
/** A subpath's entry point: the first of `relative` and then `fallbacks` (repository-relative) the program has. */
type Resolve = (pkg: Package, subpath: string, relative: string, fallbacks?: string[]) => string

/**
 * The program's modules a pattern (`/`-separated and absolute) matches that the package exposes, each with the text
 * its `*` stands for. A file that isn't a module (an ambient `global.d.ts`) exports nothing; it is context, as beside
 * entry points. The checker's module symbol counts CommonJS (`exports.one = 1`) too.
 */
function patternModules(project: Project, pattern: string): {star: string; relative: string}[] {
  const modules = project.sources
    .filter(({source, checker}) => checker.getSymbolAtLocation(source) !== undefined)
    .map(({source}) => slash(native(source.fileName)))
  return patternMatches(pattern, modules).map(({star, file}) => ({star, relative: slash(path.relative(project.root, file))}))
}

/**
 * Every program module a wildcard export target matches, as its own subpath. As in Node's subpath patterns, the
 * subpath has one `*`, and every `*` in the target stands for the same text, which takes the subpath's `*`'s place.
 * Tests and tooling directories under the pattern aren't the package's API, so they are left out.
 */
function addWildcard(
  project: Project,
  add: (subpath: string, relative: string) => void,
  pkg: Package,
  subpath: string,
  target: string,
  relative: string,
  layout: Layout[],
): void {
  const [head, tail, ...more] = subpath.split('*')
  if (tail === undefined || more.length) {
    throw new Error(
      `Package export ${code(pkg.name)} ${code(subpath)} maps to wildcard ${code(target)} without exactly one \`*\` of its own; set \`inputs.entrypoints\``,
    )
  }
  const absolute = path.resolve(project.root, relative)
  // A pattern of output (`dist/*.js`) matches the sources it is built from, the first pattern that matches any.
  for (const resolved of [absolute, ...patternSources(layout, absolute)]) {
    const matched = patternModules(project, slash(resolved))
    for (const {star, relative: file} of matched) add(`${head}${star}${tail}`, file)
    if (matched.length) return
  }
  throw new Error(`Package export wildcard ${code(target)} matched no program sources; set \`inputs.entrypoints\``)
}

/**
 * A package's entries. Format conditions (`import`, `require`) reaching different sources are combined under the
 * subpath, and environment conditions divide it into entries as `labelled` says. A wildcard's match is its entry only
 * where Node resolves it through that wildcard (`subpathKey`): a match that another key names itself, or that a more
 * specific pattern owns, is that key's, and one a key excludes with `null` is no entry.
 */
function addPackage(project: Project, resolve: Resolve, entries: Entry[], pkg: Package, layout: Layout[]): void {
  const exports = pkg.manifest.exports
  const keys = mappings(pkg.manifest).map(([subpath]) => subpath)
  for (const [subpath, value] of mappings(pkg.manifest)) {
    if (value === null) continue
    const found = branches(value)
    if (!found.some(branch => branch.targets.length)) {
      throw new Error(`Unsupported package exports for ${code(pkg.name)} ${code(subpath)}; set \`inputs.entrypoints\``)
    }
    const fallbacks = typesVersionTargets(pkg.manifest, subpath).map(target => slash(path.join(pkg.directory, target)))
    // Each set of conditions' sources, by the concrete subpath (a wildcard's match) they are for.
    const surfaces = new Map<string, {conditions: string[]; files: Map<string, Set<string>>}>()
    const wildcard = subpath.includes('*')
    for (const {conditions, targets} of found) {
      const key = JSON.stringify(conditions)
      const surface = surfaces.get(key) ?? {conditions, files: new Map<string, Set<string>>()}
      surfaces.set(key, surface)
      const put = (concrete: string, file: string): void => {
        surface.files.set(concrete, (surface.files.get(concrete) ?? new Set()).add(file))
      }
      // A subpath that exports only data or styles (`./package.json`, `./styles.css`) has no API.
      for (const target of codeTargets(targets)) {
        if (!target.startsWith('./') && exports !== undefined) {
          throw new Error(`Package export ${code(pkg.name)} ${code(subpath)} must be repository-local; set \`inputs.entrypoints\``)
        }
        const relative = slash(path.join(pkg.directory, target))
        if (target.includes('*')) {
          const add = (concrete: string, file: string): void => {
            if (subpathKey(keys, concrete) === subpath) put(concrete, resolve(pkg, concrete, file))
          }
          addWildcard(project, add, pkg, subpath, target, relative, layout)
        } else put(subpath, resolve(pkg, subpath, relative, fallbacks))
      }
    }
    const all = [...surfaces.values()].toSorted((one, other) => one.conditions.length - other.conditions.length)
    for (const concrete of new Set(all.flatMap(surface => [...surface.files.keys()]))) {
      const reached = all.flatMap(({conditions, files}) => {
        const sources = files.get(concrete)
        return sources ? [{conditions, sources}] : []
      })
      for (const [label, sources] of labelled(concrete, reached)) {
        for (const file of sources) entries.push({pkg, subpath: label, file, wildcard})
      }
    }
  }
}

/**
 * The entries a pattern in `inputs.entrypoints` names (`{"./*": "src/*.ts"}`): each program module it matches that its
 * package exposes and that it `owns` (`subpathKey`), under the subpath with the `*` its match. A pattern whose tracked
 * matches another key all owns (a `null` excluding them) has none, rather than matching nothing: they aren't read.
 */
function explicitPattern(project: Project, subpath: string, relative: string, owns: (concrete: string) => boolean): Entry[] {
  if (subpath.split('*').length !== 2) {
    throw new Error(
      `\`inputs.entrypoints\` pattern ${code(relative)} needs a subpath key with exactly one \`*\` (for example \`{"./*": "src/*.ts"}\`), not ${code(subpath)}`,
    )
  }
  const concrete = (star: string): string => subpath.split('*').join(star)
  const matched = patternModules(project, slash(path.resolve(project.root, relative)))
  if (!matched.length) {
    const tracked = patternMatches(slash(path.normalize(relative)), project.context.files)
    if (tracked.length && tracked.every(({star}) => !owns(concrete(star)))) return []
    throw new Error(`\`inputs.entrypoints\` pattern ${code(relative)} matched no program sources`)
  }
  return matched
    .filter(({star}) => owns(concrete(star)))
    .map(({star, relative: file}) => ({
      pkg: owner(project, path.resolve(project.root, file)),
      subpath: concrete(star),
      file: path.resolve(project.root, file),
      wildcard: true,
    }))
}

/**
 * The entries one package's `inputs.entrypoints` names. A pattern's match is its entry only where Node would resolve it
 * through that pattern (`subpathKey`), as in `package.json` `exports`: one another key names, or that a more specific
 * pattern or a `null` owns, is not.
 */
function explicitEntries(project: Project, resolve: Resolve, map: EntryMap): Entry[] {
  const keys = map.map(([subpath]) => subpath)
  return map.flatMap(([subpath, relative]): Entry[] => {
    if (relative === null) return []
    if (relative.includes('*')) return explicitPattern(project, subpath, relative, concrete => subpathKey(keys, concrete) === subpath)
    const pkg = owner(project, path.resolve(project.root, relative))
    return [{pkg, subpath, file: resolve(pkg, subpath, relative), wildcard: false}]
  })
}

/** Why an extraction fails when no package declares its public API and `inputs.entrypoints` names none. */
export const UNIDENTIFIED_API =
  'Cannot identify the public API. Define `package.json` `exports` or `types`, or `inputs.entrypoints` (an array of paths or a subpath-to-path object).'

/** The public API's entry points: `inputs.entrypoints`, else each package's `exports` (or `types`). */
export function apiEntries(project: Project): Entry[] {
  const explicit = inputs(project.context).entrypoints
  const entries: Entry[] = []
  const layout = layouts(project)
  const inProgram = (candidate: string): boolean => project.sources.some(item => native(item.source.fileName) === candidate)
  const resolve: Resolve = (pkg, subpath, relative, fallbacks = []) => {
    const absolute = path.resolve(project.root, relative)
    // An output file that isn't there (an unbuilt `dist/index.d.mts`) is found by the source the tsconfig builds it from.
    const candidates = [
      ...alternatives(absolute),
      ...sourcesOf(layout, absolute),
      ...fallbacks.flatMap(fallback => {
        const resolved = path.resolve(project.root, fallback)
        return [...alternatives(resolved), ...sourcesOf(layout, resolved)]
      }),
    ]
    const file = candidates.find(inProgram)
    if (!file) {
      throw new Error(
        isBuildOutput(layout, path.resolve(project.root, pkg.directory), absolute)
          ? `Public API entrypoint ${code(relative)} for ${code(pkg.name)} (${code(subpath)}) is build output, which isn't in the examined revision unless it is committed, ` +
              `and no tsconfig \`outDir\` and \`rootDir\` or \`typesVersions\` map it back to a source file. ` +
              `Set \`inputs.entrypoints\` to the package's source entry points (for example \`{".": "${slash(path.join(pkg.directory, 'src/index.ts'))}"}\`).`
          : `Public API entrypoint ${code(relative)} for ${code(pkg.name)} (${code(subpath)}) is missing or outside the selected tsconfig program. Set \`inputs.entrypoints\` to source entrypoints or include its declarations.`,
      )
    }
    return file
  }
  if (explicit !== undefined) {
    // It names a source somewhere, or says it must.
    entryMappings(explicit)
    for (const map of entryMaps(explicit)) entries.push(...explicitEntries(project, resolve, map))
    return entries
  }
  for (const pkg of project.packages) addPackage(project, resolve, entries, pkg, layout)
  if (!entries.length) {
    throw new Error(UNIDENTIFIED_API)
  }
  return entries
}
