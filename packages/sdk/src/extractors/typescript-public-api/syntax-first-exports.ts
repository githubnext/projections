// Syntax first, what an entry point exports that would otherwise be lost without a mark: an `export * from` a module that
// didn't resolve, whose names no one can list, and a class or interface whose bases reach a type that didn't resolve, or
// a global while ambient types aren't installed, whose members are then missing
// (docs/design/typescript-public-api-syntax-first.md).
import type * as TypeScript from 'typescript'
import {ambientBases, id, unresolvedBases, type Entry, type Unresolved} from '@githubnext/projections-typescript-support/api'
import {NAMESPACE, type Api, type Export} from './api.ts'
import {ANALYSIS} from './analysis.ts'

/**
 * Syntax first, the `export * from` statements an entry point reaches whose module didn't resolve, through the modules
 * it re-exports in turn: each an export of the names it stands for (`* from "zod/v4"`), with nothing resolved, which
 * `declare` draws marked. Checked, none: the extraction fails on them.
 */
export function unresolvedStars(
  api: Api,
  entry: Entry,
  checker: TypeScript.TypeChecker,
  module: TypeScript.Symbol,
): Omit<Export, 'reported'>[] {
  if (api.analysis.mode !== ANALYSIS.syntaxFirst) return []
  const ts = api.analysis.compiler
  const found: Omit<Export, 'reported'>[] = []
  const visited = new Set<TypeScript.Symbol>()
  const visit = (current: TypeScript.Symbol): void => {
    if (visited.has(current)) return
    visited.add(current)
    const exports = (current.declarations ?? []).flatMap(declaration => moduleStatements(ts, declaration)).filter(ts.isExportDeclaration)
    for (const statement of exports) {
      const star = statement.exportClause ? undefined : statement.moduleSpecifier
      if (star === undefined || !ts.isStringLiteral(star)) continue
      const reexported = checker.getSymbolAtLocation(star)
      if (reexported) visit(reexported)
      else found.push(starExport(entry, checker, statement, star.text))
    }
  }
  visit(module)
  return found
}

/** The statements of a module's declaration: a file's, or a `declare module` block's. */
function moduleStatements(ts: typeof TypeScript, declaration: TypeScript.Declaration): readonly TypeScript.Statement[] {
  if (ts.isSourceFile(declaration)) return declaration.statements
  else if (ts.isModuleDeclaration(declaration) && declaration.body && ts.isModuleBlock(declaration.body)) return declaration.body.statements
  else return []
}

/** An `export * from` a module that didn't resolve, as an export of the names it stands for. */
function starExport(
  entry: Entry,
  checker: TypeScript.TypeChecker,
  site: TypeScript.ExportDeclaration,
  module: string,
): Omit<Export, 'reported'> {
  const name = `* from ${JSON.stringify(module)}`
  return {
    entry,
    name,
    id: id(NAMESPACE, entry.pkg.name, entry.subpath, name),
    checker,
    symbol: undefined,
    declaration: undefined,
    site,
    star: module,
  }
}

/**
 * Syntax first, the types that didn't resolve a class's or interface's bases reach beyond its own `extends`, whose
 * members are then missing with nothing else to say so (see `unresolvedBases`), and, while its program lacks ambient
 * types (`types "node"`), each where its bases reach a global they may add members to (see `ambientBases`). Checked,
 * none: those fail it.
 */
export function distantBases(api: Api, checker: TypeScript.TypeChecker, symbol: TypeScript.Symbol): readonly Unresolved[] {
  const ts = api.analysis.compiler
  if (api.analysis.mode !== ANALYSIS.syntaxFirst || !(symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Interface))) return []
  const {missingAmbient, programs} = api.analysis.project
  const program = programs.find(item => item.getTypeChecker() === checker)
  const missing = (program && missingAmbient?.get(program)) ?? []
  return [...unresolvedBases(checker, symbol), ...ambientBases(checker, symbol, missing)]
}

/** The contract fact (in `contract.native`) naming the bases a declaration's members come from that didn't resolve. */
export const INCOMPLETE_FACT = 'incomplete'

/**
 * Mark a drawn export with what rendering it met (`unresolved`) and what its bases reach that didn't resolve, and record
 * those bases as {@link INCOMPLETE_FACT}: its members may be missing ones they give, so a comparison can't call a member
 * it lacks removed, or one it gains added.
 */
export function markExport(
  api: Api,
  exported: string,
  checker: TypeScript.TypeChecker,
  symbol: TypeScript.Symbol,
  unresolved: readonly Unresolved[],
): void {
  const bases = distantBases(api, checker, symbol)
  api.mark(exported, [...unresolved, ...bases])
  api.note(exported, INCOMPLETE_FACT, [...new Set(bases.map(item => item.name))].toSorted())
}
