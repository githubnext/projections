// Syntax first, what an entry point exports that would otherwise be lost without a mark: an `export * from` a module that
// didn't resolve, whose names no one can list, and a class or interface whose bases reach a type that didn't resolve,
// whose members are then missing (docs/design/typescript-public-api-syntax-first.md).
import type * as TypeScript from 'typescript'
import {
  id,
  unresolvedBases,
  unresolvedKeys,
  unresolvedType,
  type Entry,
  type Unresolved,
} from '@githubnext/projections-typescript-support/api'
import {NAMESPACE, type Api, type Export} from './api.ts'
import {ANALYSIS} from './analysis.ts'
import {forwardedModule, forwardedOwn} from './syntax-first-forwarding.ts'
import {moduleStatements} from './syntax-first-read-from.ts'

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
  // A module is looked at once each way: through runtime re-exports, and through type-only ones.
  const visited = new Map<TypeScript.Symbol, Set<boolean>>()
  const visit = (current: TypeScript.Symbol, typeOnly: boolean): void => {
    const ways = visited.get(current) ?? new Set<boolean>()
    if (ways.has(typeOnly)) return
    ways.add(typeOnly)
    visited.set(current, ways)
    const statements = (current.declarations ?? []).flatMap(declaration => moduleStatements(ts, declaration))
    for (const statement of statements) {
      if (ts.isExportAssignment(statement) && statement.isExportEquals) {
        // `export = Lib` of a module that didn't resolve forwards all it exports, as `export *` would.
        const forwarded = forwardedModule(ts, checker, statement)
        // `export = D` of a whole module that resolved (`import D = require("./bridge.cjs")`) forwards what it forwards.
        const own = forwarded ? undefined : forwardedOwn(ts, checker, statement)
        if (forwarded) found.push(starExport(entry, checker, statement, forwarded.text, typeOnly))
        else if (own) visit(own, false)
        continue
      }
      if (!ts.isExportDeclaration(statement)) continue
      const star = statement.exportClause ? undefined : statement.moduleSpecifier
      if (star === undefined || !ts.isStringLiteral(star)) continue
      const reexported = checker.getSymbolAtLocation(star)
      if (reexported) visit(reexported, typeOnly || statement.isTypeOnly)
      else found.push(starExport(entry, checker, statement, star.text, typeOnly || statement.isTypeOnly))
    }
  }
  visit(module, false)
  // A star reached at runtime by any way is a runtime one.
  const runtime = new Set(found.filter(item => !item.typeOnly).map(item => item.star))
  const seen = new Set<string>()
  const kept = found.filter(item => {
    const key = `${item.star ?? ''}\0${String(Boolean(item.typeOnly) && !runtime.has(item.star))}`
    if (seen.has(key) || (item.typeOnly && runtime.has(item.star))) return false
    seen.add(key)
    return true
  })
  // Each keeps every statement spelled alike, so where they are and whether they're type-only tell them apart.
  return kept.map(item => ({
    ...item,
    sites: found.filter(other => other.star === item.star).flatMap(other => (other.site ? [other.site] : [])),
  }))
}

/** An `export * from` a module that didn't resolve (type-only, `export type *`, or through one), as an export of the names it stands for. */
function starExport(
  entry: Entry,
  checker: TypeScript.TypeChecker,
  site: TypeScript.ExportDeclaration | TypeScript.ExportAssignment,
  module: string,
  typeOnly: boolean,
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
    typeOnly,
  }
}

/**
 * Syntax first, the types that didn't resolve a class's or interface's bases reach beyond its own `extends`, whose
 * members are then missing with nothing else to say so (see `unresolvedBases`). Checked, none: those fail it.
 */
export function distantBases(api: Api, checker: TypeScript.TypeChecker, symbol: TypeScript.Symbol): readonly Unresolved[] {
  const ts = api.analysis.compiler
  if (api.analysis.mode !== ANALYSIS.syntaxFirst || !(symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Interface))) return []
  else return unresolvedBases(checker, symbol)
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
  const syntaxFirst = api.analysis.mode === ANALYSIS.syntaxFirst
  const bases = distantBases(api, checker, symbol)
  // A member keyed by a value that didn't resolve may be one the other side names (`foo` for a `key` that is `"foo"`);
  // a private one isn't drawn, but its key keeps the checker from knowing the declaration's shape, so it is marked.
  const keyed = syntaxFirst ? unresolvedKeys(checker, symbol) : []
  const hidden = keyed.filter(item => item.hidden).map(item => placeOf(item.name.expression, item.key))
  api.mark(exported, [...unresolved, ...bases, ...hidden])
  const keys = keyed.map(item => item.key)
  // A value whose type didn't resolve (`const Foo: typeof Base`) gives its companion's statics: they're what didn't.
  const valued = syntaxFirst ? unresolvedValue(api, checker, symbol) : []
  api.note(exported, INCOMPLETE_FACT, [...new Set([...bases.map(item => item.name), ...keys, ...valued])].toSorted())
}

/** Whether `node` is inside one of `containers`, in the same file. */
const inside = (node: TypeScript.Node, containers: readonly TypeScript.Node[]): boolean =>
  containers.some(container => container.getSourceFile() === node.getSourceFile() && container.pos <= node.pos && node.end <= container.end)

/**
 * Syntax first, record on a member of an incomplete container that its own body doesn't declare (one it inherits, or
 * the constructor the checker makes for it) the bases its container's members come from that didn't resolve: its shape
 * is theirs, so a comparison can't tell its change from theirs.
 */
export function noteInherited(
  api: Api,
  parent: string,
  member: {readonly id: string; readonly label?: string},
  container: TypeScript.Symbol,
  symbol: TypeScript.Symbol | undefined,
): void {
  const bases = api.noted().get(parent)?.[INCOMPLETE_FACT]
  if (!Array.isArray(bases) || !bases.length) return
  const ts = api.analysis.compiler
  const declarations = container.declarations ?? []
  const declared = (): boolean => {
    if (symbol) return (symbol.declarations ?? []).some(declaration => inside(declaration, declarations))
    // A member without a symbol: a constructor, its own where the class writes one, or one keyed as written.
    const label = member.label ?? ''
    if (label === 'constructor') return declarations.some(item => ts.isClassLike(item) && item.members.some(ts.isConstructorDeclaration))
    else return label.startsWith('[')
  }
  if (!declared()) api.note(member.id, INCOMPLETE_FACT, bases)
}

/** What a symbol's value is written with, where its type didn't resolve (`typeof Base`), or nothing. */
function unresolvedValue(api: Api, checker: TypeScript.TypeChecker, symbol: TypeScript.Symbol): string[] {
  const ts = api.analysis.compiler
  const value = symbol.valueDeclaration
  if (value === undefined || !(symbol.flags & ts.SymbolFlags.Variable)) return []
  if (!unresolvedType(checker.getTypeOfSymbolAtLocation(symbol, value))) return []
  const written = ts.isVariableDeclaration(value) ? value.type : undefined
  return [written ? written.getText(written.getSourceFile()) : symbol.name]
}

/** Where a node is written, recorded by `name`. */
function placeOf(node: TypeScript.Node, name: string): Unresolved {
  const source = node.getSourceFile()
  return {name, file: source.fileName, line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1}
}
