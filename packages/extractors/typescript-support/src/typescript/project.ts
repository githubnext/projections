import path from 'node:path'
import type ts from 'typescript'
import {containedPath, sourcePath, type ExtractorContext} from '../shared.js'
import {compareIds} from '../values.js'
import {code, entryMappings, inputs, native, slash, sourceExtension, strings, type Package, type Project} from './model.js'
import {SourceFiles} from './files.js'
import {createHosts, readLibraries} from './hosts.js'
import {apiPackages} from './packages.js'
import {exposed, patternMatch} from './patterns.js'
import {buildPrograms} from './programs.js'

/**
 * The tsconfig files `inputs.tsconfig` or `inputs.tsconfigs` select, or those nearest the entry points (with the
 * entry points each owns), or the root's.
 */
function selectedConfigs(options: ReturnType<typeof inputs>, files: SourceFiles, entryFiles: string[]): Selection {
  if (options.tsconfig !== undefined && options.tsconfigs !== undefined) {
    throw new Error('Use `inputs.tsconfig` or `inputs.tsconfigs`, not both')
  }
  if (options.tsconfig !== undefined) return {configs: strings([options.tsconfig], 'inputs.tsconfig')}
  if (options.tsconfigs !== undefined) {
    const configs = strings(options.tsconfigs, 'inputs.tsconfigs')
    return {configs, owners: selectedOwners(files.root, configs, entryFiles), adopt: true}
  }
  return nearestConfigs(files, entryFiles)
}

/** The tsconfig files a program is built from, and the one each entry point belongs to (see `buildPrograms`). */
interface Selection {
  configs: string[]
  owners?: Map<string, string>
  adopt?: boolean
}

/**
 * Of several selected tsconfig files (a package's each), the one each entry point belongs to: the nearest above it,
 * as its package's, even where its `include` leaves the entry point out. One none is above goes to the first.
 */
function selectedOwners(root: string, configs: string[], entryFiles: string[]): Map<string, string> | undefined {
  if (configs.length < 2) return undefined
  const owners = new Map<string, string>()
  const selected = configs.map(config => {
    const resolved = path.resolve(root, config)
    return {config: resolved, directory: path.dirname(resolved) + path.sep}
  })
  for (const file of entryFiles) {
    const entry = path.resolve(root, file)
    let nearest: (typeof selected)[number] | undefined
    for (const item of selected) {
      if (entry.startsWith(item.directory) && item.directory.length > (nearest?.directory.length ?? -1)) nearest = item
    }
    if (nearest) owners.set(entry, nearest.config)
  }
  return owners
}

/**
 * Without a selected tsconfig, the one an editor would use for each entry point: the nearest `tsconfig.json` above it,
 * so its `paths` and `baseUrl` apply, and only it; an entry point without one gets the default options. Without entry
 * points, the root's, if any.
 */
function nearestConfigs(files: SourceFiles, entryFiles: string[]): Selection {
  if (!entryFiles.length) return {configs: files.texts.has(path.join(files.root, 'tsconfig.json')) ? ['tsconfig.json'] : []}
  const owners = new Map<string, string>()
  for (const file of entryFiles) {
    for (let directory = path.dirname(path.resolve(files.root, file)); files.within(directory); directory = path.dirname(directory)) {
      if (files.texts.has(path.join(directory, 'tsconfig.json'))) {
        owners.set(path.resolve(files.root, file), path.join(directory, 'tsconfig.json'))
        break
      }
      if (directory === files.root) break
    }
  }
  const configs = [...new Set(owners.values())].map(config => slash(path.relative(files.root, config))).toSorted()
  return {configs, owners}
}

/** The tracked sources a pattern in `inputs.entrypoints` (`src/*.ts`) matches that its package exposes. */
function patternFiles(tracked: readonly string[], pattern: string): string[] {
  // As a path is: `./src/./*.ts` is `src/*.ts`, as the entries it gives are resolved.
  const normalized = slash(path.normalize(pattern))
  return tracked.filter(file => {
    if (!sourceExtension.test(file) || file.split('/').includes('node_modules')) return false
    const star = patternMatch(normalized, file)
    return star !== undefined && exposed(normalized, file)
  })
}

/**
 * The files `inputs.entrypoints` names, as an array (of paths and subpath-to-path objects) or a subpath-to-path object,
 * with each pattern's matches.
 */
function selectedEntryFiles(options: ReturnType<typeof inputs>, tracked: readonly string[]): string[] {
  if (options.entrypoints === undefined) return []
  const entryFiles = [...new Set(entryMappings(options.entrypoints).map(([, file]) => file))]
  return entryFiles.flatMap(file => (file.includes('*') ? patternFiles(tracked, file) : [file]))
}

/** Tracked sources, manifests and tsconfig files: what the compiler starts from. */
async function loadTracked(context: ExtractorContext, files: SourceFiles): Promise<void> {
  for (const file of context.files.toSorted()) {
    if (
      (sourceExtension.test(file) || path.basename(file) === 'package.json' || /^tsconfig.*\.json$/u.test(path.basename(file))) &&
      !file.split('/').includes('node_modules')
    ) {
      await containedPath(context, file)
      await files.load(path.join(files.root, file), true)
    }
  }
}

/** The programs' repository sources, outside `node_modules`, each with its program's checker. */
function programSources(files: SourceFiles, programs: Project['programs']): Project['sources'] {
  const sources: Project['sources'] = []
  const seen = new Set<string>()
  // A file is read with the program it is a root of, such as an entry point's own, whose options are its package's;
  // any other with the first program that reaches it (a bundle another package's entry point imports, say).
  const reached = (program: ts.Program) => program.getSourceFiles().map(source => ({source, program}))
  const roots = programs.flatMap(program =>
    program
      .getRootFileNames()
      .flatMap(name => program.getSourceFile(name) ?? [])
      .map(source => ({source, program})),
  )
  for (const {source, program} of [...roots, ...programs.flatMap(reached)]) {
    const outside = !files.within(source.fileName) || native(source.fileName).includes(`${path.sep}node_modules${path.sep}`)
    if (seen.has(source.fileName) || outside) continue
    seen.add(source.fileName)
    if (sourceExtension.test(source.fileName)) sources.push({source, checker: program.getTypeChecker()})
  }
  if (!sources.length) {
    throw new Error('No TypeScript/JavaScript sources found; provide tracked source files and `inputs.tsconfig` or `inputs.entrypoints`')
  }
  return sources.toSorted((a, b) => compareIds(a.source.fileName, b.source.fileName))
}

/** Whether an API package was found in the repository, rather than being the stand-in for its root (`apiPackages`). */
export const foundPackage = (pkg: Package): boolean => pkg.directory !== '' || Object.keys(pkg.manifest).length > 0

/**
 * A tsconfig read alone (`--only`) that adds nothing to the group: it owns none of the definition's entry points, or
 * its programs hold none of the group's API packages.
 */
export class AddsNothingAlone extends Error {
  constructor() {
    super("The tsconfig read alone holds none of the group's API")
  }
}

/** The directory of the package a source belongs to: the nearest above it with a `package.json`, else the root. */
function packageDirectory(files: SourceFiles, source: string): string {
  for (let directory = path.dirname(source); files.within(directory); directory = path.dirname(directory)) {
    if (files.texts.has(path.join(directory, 'package.json'))) return directory
    if (directory === files.root) break
  }
  return files.root
}

/**
 * Of a grouped definition, the request reading only its tsconfig `only` reads: the items of
 * `inputs.entrypoints` (a path, or one package's subpath map) whose sources it owns as the group assigns them (the
 * nearest selected tsconfig above each, the first when none is), so each is read with the same options as in the group.
 * An item is one package's API, so one whose sources different tsconfigs own can't be read apart, and nor can a
 * package whose items different tsconfigs own: which of its subpaths reports a declaration is decided across them all. Throws
 * `AddsNothingAlone` when entry points are named and it owns none.
 */
function readAlone(context: ExtractorContext, files: SourceFiles, only: string): ExtractorContext {
  const options = inputs(context)
  const selection = selectedConfigs(options, files, selectedEntryFiles(options, context.files))
  const resolve = (file: string): string => path.resolve(files.root, file)
  // `only` is one of the tsconfigs as the definition writes it, which the group's owners are resolved from.
  const isTarget = (config: string): boolean => config === only
  if (!selection.configs.some(isTarget)) throw new Error(`${code(only)} is not one of the definition's \`inputs.tsconfigs\` as written`)
  const target = resolve(only)
  const {entrypoints} = options
  if (entrypoints === undefined) return context
  const [first] = selection.configs
  const ownerOf = (file: string): string | undefined => selection.owners?.get(resolve(file)) ?? (first && resolve(first))
  const items = Array.isArray(entrypoints) ? entrypoints : [entrypoints]
  // Each package's entry points are read together: which subpath reports a declaration is decided across all of them.
  const packageOwners = new Map<string, Set<string | undefined>>()
  const owned = items.filter(item => {
    const sources = selectedEntryFiles({entrypoints: [item]}, context.files)
    const owners = new Set(sources.map(ownerOf))
    if (owners.size > 1) {
      throw new Error(
        `An item of \`inputs.entrypoints\` names sources of several of \`inputs.tsconfigs\` (${sources.map(code).join(', ')}), so its packages can't be read apart`,
      )
    }
    for (const source of sources) {
      const directory = packageDirectory(files, resolve(source))
      packageOwners.set(directory, new Set([...(packageOwners.get(directory) ?? []), ...owners]))
    }
    return owners.has(target)
  })
  for (const [directory, owners] of packageOwners) {
    if (owners.size > 1 && owners.has(target)) {
      throw new Error(
        `The entry points of the package in ${code(slash(path.relative(files.root, directory)) || '.')} belong to several of \`inputs.tsconfigs\`, so it can't be read apart from them`,
      )
    }
  }
  if (!owned.length) throw new AddsNothingAlone()
  const definition = {...context.input.projection.definition, inputs: {...options, entrypoints: owned}}
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}

export async function projectFor(requested: ExtractorContext): Promise<Project> {
  const root = await sourcePath(requested, '.')
  const files = new SourceFiles(requested, root)
  await loadTracked(requested, files)
  // Read alone (`--only`), the request names only that tsconfig's entry points, and only its programs are built.
  const context = requested.only === undefined ? requested : readAlone(requested, files, requested.only)
  const options = inputs(context)
  const entryFiles = selectedEntryFiles(options, context.files)
  const {configs, owners, adopt} = selectedConfigs(options, files, entryFiles)
  for (const file of [...configs, ...entryFiles]) {
    await containedPath(context, file)
    await files.load(path.join(root, file), true)
  }
  const libraries = await readLibraries()
  const hosts = createHosts(files, libraries)
  const {programs, errors, roots} = await buildPrograms(files, hosts, configs, entryFiles, owners, adopt, requested.only)
  // The group's packages, chosen from all its roots, of those the programs built own.
  const packages = apiPackages(files, programs, entryFiles, configs, roots)
  // Without entry points, the API packages found, not the stand-in for the repository root `apiPackages` adds when none
  // is its root; with them, the stand-in may hold their API.
  if (requested.only !== undefined && !entryFiles.length && !packages.some(foundPackage)) throw new AddsNothingAlone()
  return {
    context,
    root,
    texts: files.texts,
    packages,
    programs,
    errors,
    sources: programSources(files, programs),
    libraries: native(libraries.directory),
  }
}
