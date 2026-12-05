import path from 'node:path'
import {containedPath, record, sourcePath, type ExtractorContext} from '../shared.js'
import {compareIds} from '../values.js'
import {inputs, native, slash, sourceExtension, strings, type Project} from './model.js'
import {SourceFiles} from './files.js'
import {createHosts, readLibraries} from './hosts.js'
import {apiPackages} from './packages.js'
import {exposed, patternMatch} from './patterns.js'
import {buildPrograms} from './programs.js'

/**
 * The tsconfig files `inputs.tsconfig` or `inputs.tsconfigs` select, or those nearest the entry points (with the
 * entry points each owns), or the root's.
 */
function selectedConfigs(
  options: ReturnType<typeof inputs>,
  files: SourceFiles,
  entryFiles: string[],
): {configs: string[]; owners?: Map<string, string>} {
  if (options.tsconfig !== undefined && options.tsconfigs !== undefined) {
    throw new Error('Use `inputs.tsconfig` or `inputs.tsconfigs`, not both')
  }
  if (options.tsconfig !== undefined) return {configs: strings([options.tsconfig], 'inputs.tsconfig')}
  if (options.tsconfigs !== undefined) return {configs: strings(options.tsconfigs, 'inputs.tsconfigs')}
  return nearestConfigs(files, entryFiles)
}

/**
 * Without a selected tsconfig, the one an editor would use for each entry point: the nearest `tsconfig.json` above it,
 * so its `paths` and `baseUrl` apply, and only it; an entry point without one gets the default options. Without entry
 * points, the root's, if any.
 */
function nearestConfigs(files: SourceFiles, entryFiles: string[]): {configs: string[]; owners?: Map<string, string>} {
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

/** The files `inputs.entrypoints` names, as an array or a subpath-to-path object, with each pattern's matches. */
function selectedEntryFiles(options: ReturnType<typeof inputs>, tracked: readonly string[]): string[] {
  const explicit = options.entrypoints
  const entryFiles =
    explicit === undefined
      ? []
      : Array.isArray(explicit)
        ? strings(explicit, 'inputs.entrypoints')
        : Object.values(record(explicit, 'inputs.entrypoints')).map(value => {
            if (typeof value !== 'string' || !value.trim()) {
              throw new Error('`inputs.entrypoints` values must be repository-relative filenames')
            }
            return value
          })
  if (explicit !== undefined && !entryFiles.length) throw new Error('`inputs.entrypoints` must not be empty')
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
  for (const program of programs) {
    for (const source of program.getSourceFiles()) {
      if (
        seen.has(source.fileName) ||
        !files.within(source.fileName) ||
        native(source.fileName).includes(`${path.sep}node_modules${path.sep}`)
      ) {
        continue
      }
      seen.add(source.fileName)
      if (sourceExtension.test(source.fileName)) sources.push({source, checker: program.getTypeChecker()})
    }
  }
  if (!sources.length) {
    throw new Error('No TypeScript/JavaScript sources found; provide tracked source files and `inputs.tsconfig` or `inputs.entrypoints`')
  }
  return sources.toSorted((a, b) => compareIds(a.source.fileName, b.source.fileName))
}

export async function projectFor(context: ExtractorContext): Promise<Project> {
  const options = inputs(context)
  const root = await sourcePath(context, '.')
  const files = new SourceFiles(context, root)
  await loadTracked(context, files)
  const entryFiles = selectedEntryFiles(options, context.files)
  const {configs, owners} = selectedConfigs(options, files, entryFiles)
  for (const file of [...configs, ...entryFiles]) {
    await containedPath(context, file)
    await files.load(path.join(root, file), true)
  }
  const libraries = await readLibraries()
  const {programs, errors} = await buildPrograms(files, createHosts(files, libraries), configs, entryFiles, owners)
  const packages = apiPackages(files, programs, entryFiles, configs)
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
