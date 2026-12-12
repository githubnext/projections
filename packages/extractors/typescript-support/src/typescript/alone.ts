// A grouped definition's tsconfig read alone (the helper's `--only`), as the group reads it: the native CLI reads a group
// one tsconfig at a time when it runs out of memory read together.
import path from 'node:path'
import type {ExtractorContext} from '../shared.js'
import type {Json} from '../types.js'
import {code, inputs, slash, type Package} from './model.js'
import type {SourceFiles} from './files.js'
import type {Selection} from './selection.js'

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
export function readAlone(
  context: ExtractorContext,
  files: SourceFiles,
  only: string,
  {selection, sources}: {selection: Selection; sources: (item: Json) => string[]},
): ExtractorContext {
  const options = inputs(context)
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
    const itemSources = sources(item)
    const owners = new Set(itemSources.map(ownerOf))
    if (owners.size > 1) {
      throw new Error(
        `An item of \`inputs.entrypoints\` names sources of several of \`inputs.tsconfigs\` (${itemSources.map(code).join(', ')}), so its packages can't be read apart`,
      )
    }
    for (const source of itemSources) {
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
