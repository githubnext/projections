// The facts about what a public API's entry points export that typescript-public-api's passes share: the symbols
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
 */
export function exportedSymbols(project: Project, entries: Entry[]): {exported: Set<ts.Symbol>; qualified: Map<ts.Symbol, string>} {
  const exported = new Set<ts.Symbol>()
  const qualified = new Map<ts.Symbol, string>()
  const namespaces: [ts.TypeChecker, ts.Symbol, string][] = []
  for (const entry of entries) {
    const {checker} = entrySource(project, entry)
    const module = entryModule(project, entry)
    for (const symbol of checker.getExportsOfModule(module)) {
      const resolved = resolve(checker, symbol)
      if (!resolved) continue
      exported.add(resolved)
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
  return {exported, qualified}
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

/**
 * Which entry reports each declaration a wildcard subpath (`./*`) reaches. A package exposing every module reaches a
 * declaration through each module that re-exports it, but it is the package's API once: under a subpath of its own
 * when one exports it, else under the wildcard subpath of the module declaring it, else under the first that
 * re-exports it. Declarations are compared within a package.
 */
export function wildcardReporters(
  project: Project,
  entries: Entry[],
): (entry: Entry, name: string, declaration: ts.Declaration) => boolean {
  const key = (entry: Entry, declaration: ts.Declaration): string =>
    `${entry.pkg.name}\0${declaration.getSourceFile().fileName}\0${declaration.pos}`
  const fixed = new Set<string>()
  const reporters = new Map<string, {entry: Entry; name: string}>()
  for (const entry of entries) {
    const {checker} = entrySource(project, entry)
    for (const alias of checker.getExportsOfModule(entryModule(project, entry))) {
      const symbol = resolve(checker, alias)
      const declaration = symbol?.valueDeclaration ?? symbol?.declarations?.[0]
      if (!declaration) continue
      const found = key(entry, declaration)
      if (!entry.wildcard) {
        fixed.add(found)
        continue
      }
      const declaring = (candidate: Entry): boolean => native(declaration.getSourceFile().fileName) === candidate.file
      const current = reporters.get(found)
      if (!current || (declaring(entry) && !declaring(current.entry))) reporters.set(found, {entry, name: alias.name})
    }
  }
  return (entry, name, declaration) => {
    if (!entry.wildcard) return true
    const found = key(entry, declaration)
    const reporter = reporters.get(found)
    return !fixed.has(found) && reporter?.entry === entry && reporter.name === name
  }
}
