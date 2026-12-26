// The facts about what a public API's entry points export that typescript-public-api's stages share: the symbols
// spelled by name in signatures, the package owning each source and which entry reports a declaration a wildcard
// subpath reaches.
import path from 'node:path'
import type ts from 'typescript'
import {native, type Project} from './model.js'
import {typesOnlyNamespace} from './declaration.js'
import type {Entry} from './entries.js'
import {entryModule, entrySource} from './modules.js'
import {resolve} from './symbols.js'
import {textOrder} from './printing.js'

/**
 * Every symbol an entry point exports, resolved through aliases: these are spelled by name in signatures. So are the
 * exported members of an exported namespace of types, by the namespace's name (`API.Left`), which `qualified` gives.
 * `names` gives the name an entry point exports each by, the first in name order where several do (`export {Socket as
 * Connection}` is `Connection`).
 */
export function exportedSymbols(
  project: Project,
  entries: Entry[],
): {exported: Set<ts.Symbol>; qualified: Map<ts.Symbol, string>; names: Map<ts.Symbol, string>} {
  const exported = new Set<ts.Symbol>()
  const qualified = new Map<ts.Symbol, string>()
  const names = new Map<ts.Symbol, string>()
  const namespaces: [ts.TypeChecker, ts.Symbol, string][] = []
  for (const entry of entries) {
    const {checker} = entrySource(project, entry)
    const module = entryModule(project, entry)
    for (const symbol of checker.getExportsOfModule(module)) {
      const resolved = resolve(checker, symbol)
      if (!resolved) continue
      exported.add(resolved)
      const known = names.get(resolved)
      if (known === undefined || textOrder(symbol.name, known) < 0) names.set(resolved, symbol.name)
      if (typesOnlyNamespace(resolved)) namespaces.push([checker, resolved, symbol.name])
    }
  }
  // After the entry points' own exports, which keep their own names. A namespace exported under several names is
  // named by the first in name order, and so are its members, whatever order the entry points export them in.
  const byName = <T>(items: T[], name: (item: T) => string): T[] => items.toSorted((a, b) => textOrder(name(a), name(b)))
  namespaces.splice(0, namespaces.length, ...byName(namespaces, ([, , name]) => name))
  for (let next = namespaces.shift(); next; next = namespaces.shift()) {
    const [checker, namespace, name] = next
    for (const member of byName(checker.getExportsOfModule(namespace), item => item.name)) {
      const resolved = resolve(checker, member)
      if (!resolved || exported.has(resolved)) continue
      exported.add(resolved)
      qualified.set(resolved, `${name}.${member.name}`)
      if (typesOnlyNamespace(resolved)) namespaces.push([checker, resolved, `${name}.${member.name}`])
    }
  }
  return {exported, qualified, names}
}

/**
 * The package each source file belongs to: the directory of the nearest package manifest above it, or the
 * repository root. A type another package declares is that package's API, so it is spelled by name.
 */
export function packageOwners(project: Project): (file: string) => string {
  const owners = new Map<string, string>()
  const owner = (directory: string): string => {
    const known = owners.get(directory)
    if (known !== undefined) return known
    const parent = path.dirname(directory)
    const found =
      project.texts.has(path.join(directory, 'package.json')) || directory === project.root || parent === directory
        ? directory
        : owner(parent)
    owners.set(directory, found)
    return found
  }
  return file => owner(path.dirname(native(file)))
}

/** An export of an entry point: the name it exports a declaration as. */
export interface Exported {
  readonly entry: Entry
  readonly name: string
  /** The declaration it resolves to, if any. */
  readonly declaration: ts.Declaration | undefined
  /** Whether the entry point exports it only as a type, giving it a distinct surface from a runtime export. */
  readonly typeOnly?: boolean
}

/**
 * Which entry reports each declaration a wildcard subpath (`./*`) reaches, among `exports`. A package exposing every
 * module reaches a declaration through each module that re-exports it, but each distinct surface (runtime vs type-only)
 * is the package's API once: under a subpath of its own when one of `exports` exports that surface, else under the
 * wildcard subpath of the module declaring it, else under the first that re-exports it. Declarations are compared
 * within a package.
 */
export function wildcardReporters(
  exports: readonly Exported[],
): (entry: Entry, name: string, declaration: ts.Declaration, typeOnly?: boolean) => boolean {
  const key = (entry: Entry, declaration: ts.Declaration, typeOnly?: boolean): string =>
    `${entry.pkg.name}\0${declaration.getSourceFile().fileName}\0${declaration.pos}\0${typeOnly ? 'type' : 'value'}`
  const fixed = new Set<string>()
  const reporters = new Map<string, {entry: Entry; name: string}>()
  for (const {entry, name, declaration, typeOnly} of exports) {
    if (!declaration) continue
    const found = key(entry, declaration, typeOnly)
    if (!entry.wildcard) {
      fixed.add(found)
      continue
    }
    const declaring = (candidate: Entry): boolean => native(declaration.getSourceFile().fileName) === candidate.file
    const current = reporters.get(found)
    if (!current || (declaring(entry) && !declaring(current.entry))) reporters.set(found, {entry, name})
  }
  return (entry, name, declaration, typeOnly) => {
    if (!entry.wildcard) return true
    const found = key(entry, declaration, typeOnly)
    const reporter = reporters.get(found)
    return !fixed.has(found) && reporter?.entry === entry && reporter.name === name
  }
}
