// Syntax first, what a marked declaration was read from (`readFrom`): a digest of its source, and of what could supply
// what it asks for that didn't resolve, so a change to either is a change though what it gets is the same.
import type * as TypeScript from 'typescript'
import {readFrom, statementOf} from '@githubnext/projections-typescript-support/api'
import type {Api} from './api.ts'

/**
 * The contract fact (in `contract.native`) of a marked declaration's source: a digest of its text and the imports it
 * names (see `readFrom`), so a change to what it asks for is a change though what it gets is the same.
 */
export const READ_FROM_FACT = 'readFrom'

/** What each way to an export was read from, by its ID, for each composition's API. */
const contributions = new WeakMap<Api, Map<string, Set<string>>>()

/** Syntax first, record what a marked entity was read from (`READ_FROM_FACT`), `more` beside it; nothing for one that isn't marked. */
export function noteReadFrom(
  api: Api,
  id: string,
  checker: TypeScript.TypeChecker,
  declaration: TypeScript.Node | undefined,
  more: readonly TypeScript.Node[] = [],
): void {
  if (declaration === undefined || !api.marked().has(id)) return
  const ts = api.analysis.compiler
  const statements = [...new Set([declaration, ...more].map(statementOf))]
  // A specifier's module (`"@api"` in `export {run} from "@api"`), which says what it asks for where it doesn't resolve.
  const modules = statements.flatMap(statement => {
    const asked = askedOf(ts, checker, statement)
    return asked === undefined ? [] : [asked]
  })
  const nodes = [...new Set([...statements, ...modules, ...statements.flatMap(statement => starsBehind(ts, checker, statement))])]
  // Each way to it (each format condition's target, read by its own program) adds what it was read from.
  const ways = contributions.get(api) ?? new Map<string, Set<string>>()
  contributions.set(api, ways)
  const digests = ways.get(id) ?? new Set<string>()
  ways.set(id, digests)
  digests.add(readFrom(checker, nodes, api.analysis.project.root))
  api.note(id, READ_FROM_FACT, [...digests].toSorted().join(' '))
}

/** The import a local export names (`export {run}`, `export default run`), whose module it asks. */
function localImport(ts: typeof TypeScript, checker: TypeScript.TypeChecker, node: TypeScript.Node): TypeScript.Symbol | undefined {
  if (ts.isExportSpecifier(node) && !node.parent.parent.moduleSpecifier) return checker.getExportSpecifierLocalTargetSymbol(node)
  else if (ts.isExportAssignment(node) && ts.isIdentifier(node.expression)) return checker.getSymbolAtLocation(node.expression)
  else return undefined
}

/** The module an import or re-export asks (`"./barrel.js"`), through the import a local `export {run}` re-exports. */
function askedOf(ts: typeof TypeScript, checker: TypeScript.TypeChecker, node: TypeScript.Node): TypeScript.Expression | undefined {
  const local = localImport(ts, checker, node)
  const at = local?.declarations?.[0] ?? node
  const statement = ts.findAncestor(at, item => ts.isImportDeclaration(item) || ts.isExportDeclaration(item))
  return statement && (ts.isImportDeclaration(statement) || ts.isExportDeclaration(statement)) ? statement.moduleSpecifier : undefined
}

/**
 * The re-exports of the package's own modules a statement's import or re-export asks a name of, through the ones they
 * re-export in turn (`export {run} from "./barrel.js"`, the barrel's `export * from "legacy"`): where a name didn't
 * resolve, any of them may be what would supply it.
 */
export function starsBehind(ts: typeof TypeScript, checker: TypeScript.TypeChecker, statement: TypeScript.Node): TypeScript.Node[] {
  const specifier = askedOf(ts, checker, statement)
  const found: TypeScript.Node[] = []
  const seen = new Set<TypeScript.Symbol>()
  const visit = (module: TypeScript.Symbol | undefined): void => {
    if (module === undefined || seen.has(module)) return
    seen.add(module)
    for (const declaration of module.declarations ?? []) {
      if (declaration.getSourceFile().fileName.includes('/node_modules/')) continue
      // Its re-exports, named (`export {run} from "./barrel.js"`) or not, each a way a name may reach it.
      for (const item of moduleStatements(ts, declaration)) {
        if (!ts.isExportDeclaration(item) || item.moduleSpecifier === undefined) continue
        found.push(item)
        visit(checker.getSymbolAtLocation(item.moduleSpecifier))
      }
    }
  }
  if (specifier !== undefined) visit(checker.getSymbolAtLocation(specifier))
  return found
}

/** The statements of a module's declaration: a file's, or a `declare module` block's. */
export function moduleStatements(ts: typeof TypeScript, declaration: TypeScript.Declaration): readonly TypeScript.Statement[] {
  if (ts.isSourceFile(declaration)) return declaration.statements
  else if (ts.isModuleDeclaration(declaration) && declaration.body && ts.isModuleBlock(declaration.body)) return declaration.body.statements
  else return []
}
