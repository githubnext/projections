import type * as TypeScript from 'typescript'
import {isTypeOnlyExport, resolve} from '@githubnext/projections-typescript-support/api'
import type {Api} from './api.ts'
import {strippedDeclaration, strippedInternal} from './internal.ts'

export type Seen = Map<TypeScript.SourceFile | TypeScript.ModuleBlock, Map<string, Path | undefined>>
interface Path {
  alias: TypeScript.Symbol
  typeOnly: boolean
}

/** Search public paths in order. A cycle isn't a path, and stars never forward default. */
export function route(
  api: Api,
  checker: TypeScript.TypeChecker,
  source: TypeScript.SourceFile,
  alias: TypeScript.Symbol,
  seen: Seen,
): Path | undefined {
  // A cycle contributes nothing. A completed path can be reached again through a value star after a type star.
  const names = seen.get(source) ?? new Map<string, Path | undefined>()
  if (names.has(alias.name)) return names.get(alias.name)
  seen.set(source, names)
  names.set(alias.name, undefined)
  const result = findRoute(api, checker, source, alias, seen)
  names.set(alias.name, result)
  return result
}

function findRoute(
  api: Api,
  checker: TypeScript.TypeChecker,
  source: TypeScript.SourceFile,
  alias: TypeScript.Symbol,
  seen: Seen,
): Path | undefined {
  const ts = api.analysis.compiler
  const own = alias.declarations?.some(node => node.getSourceFile() === source)
  let lostTarget = false
  // A named hop may resolve to a different symbol after its target barrel is stripped.
  for (const node of alias.declarations ?? []) {
    if (node.getSourceFile() !== source || !ts.isExportSpecifier(node)) continue
    const statement = node.parent.parent
    if (!statement.moduleSpecifier || strippedDeclaration(api, checker, statement)) continue
    const name = (node.propertyName ?? node.name).text
    const target = checker.getSymbolAtLocation(statement.moduleSpecifier)
    const file = target?.valueDeclaration
    if (!target || !file || !ts.isSourceFile(file)) continue
    const next = checker.getExportsOfModule(target).find(candidate => candidate.name === name)
    if (!next) continue
    const path = route(api, checker, file, next, seen)
    if (path) return {alias: path.alias, typeOnly: path.typeOnly || statement.isTypeOnly || node.isTypeOnly}
    lostTarget = true
  }
  const hidden = lostTarget || hiddenAlias(api, checker, alias) || strippedInternal(api, checker, resolve(checker, alias))
  if (own && !hidden) {
    const module = checker.getSymbolAtLocation(source)
    return {alias, typeOnly: !!module && isTypeOnlyExport(checker, module, alias.name)}
  }
  if (alias.name === 'default') return undefined
  const match = starPath(api, checker, source.statements, alias.name, seen)
  if (match.found || hidden) return match.path
  return {alias, typeOnly: false}
}

export function starPath(
  api: Api,
  checker: TypeScript.TypeChecker,
  statements: readonly TypeScript.Statement[],
  name: string,
  seen: Seen,
): {found: boolean; path: Path | undefined; statement: TypeScript.ExportDeclaration | undefined} {
  const ts = api.analysis.compiler
  let chosen: TypeScript.ExportDeclaration | undefined
  let found = false
  let typePath: Path | undefined
  for (const statement of statements) {
    if (!ts.isExportDeclaration(statement) || statement.exportClause || !statement.moduleSpecifier) continue
    const target = checker.getSymbolAtLocation(statement.moduleSpecifier)
    if (!target) continue
    const exported = checker.getExportsOfModule(target).find(candidate => candidate.name === name)
    if (!exported) continue
    found = true
    if (strippedDeclaration(api, checker, statement)) continue
    const file = target.valueDeclaration
    const result =
      file && ts.isSourceFile(file)
        ? route(api, checker, file, exported, seen)
        : {alias: exported, typeOnly: isTypeOnlyExport(checker, target, name)}
    if (!result) continue
    if (!statement.isTypeOnly && !result.typeOnly) return {found, path: result, statement}
    chosen ??= statement
    typePath ??= {alias: result.alias, typeOnly: true}
  }
  return {found, path: typePath, statement: chosen}
}
/** Check the alias on this path, not the first symbol the entry's export table happened to choose. */
function hiddenAlias(api: Api, checker: TypeScript.TypeChecker, alias: TypeScript.Symbol): boolean {
  const ts = api.analysis.compiler
  const visited = new Set<TypeScript.Symbol>()
  for (let step: TypeScript.Symbol | undefined = alias; step && step.flags & ts.SymbolFlags.Alias; step = immediate(checker, step)) {
    if (visited.has(step)) return false
    visited.add(step)
    // A name another statement also exports, publicly, stays.
    const declarations = step.declarations ?? []
    if (declarations.length && declarations.every(declaration => internalStatement(api, checker, declaration))) return true
  }
  return false
}

/** The symbol an alias names, one step on, or none. */
function immediate(checker: TypeScript.TypeChecker, alias: TypeScript.Symbol): TypeScript.Symbol | undefined {
  return checker.getImmediateAliasedSymbol(alias)
}

/**
 * Whether an alias's declaration is a specifier of, or is, an export, export assignment or import-equals statement that the project
 * emitting its file strips (`strippedDeclaration`).
 */
function internalStatement(api: Api, checker: TypeScript.TypeChecker, declaration: TypeScript.Declaration): boolean {
  const ts = api.analysis.compiler
  if (ts.isExportSpecifier(declaration)) return strippedDeclaration(api, checker, declaration.parent.parent)
  if (ts.isNamespaceExport(declaration)) return strippedDeclaration(api, checker, declaration.parent)
  // `export import Alias = Namespace.Value` and `export default local` are statements of their own.
  if (ts.isImportEqualsDeclaration(declaration) || ts.isExportAssignment(declaration)) {
    return strippedDeclaration(api, checker, declaration)
  }
  return false
}
