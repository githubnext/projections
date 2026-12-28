// Syntax first: what a declaration marked as using types that didn't resolve was read from. Two revisions can write it
// the same and mark the same names while asking for something else: an import of a module that isn't there renamed
// under the same local name (`import {X as Local}` to `{Y as Local}`), an initializer whose inferred type didn't
// resolve (`get(1)` to `get(2)`), a JSDoc type, a local declaration its type is read from. A digest of their source,
// as written, and of the imports they name tells them apart.
import {createHash} from 'node:crypto'
import path from 'node:path'
import ts from 'typescript'
import {READ_FROM_DIGITS} from '../constants.js'
import {missingModuleAt} from './missing-modules.js'
import {textOrder} from './printing.js'

/** What an import alias asks for (`import("dep").X`, `import("dep")` for a namespace), or nothing for any other symbol. */
function importOrigin(symbol: ts.Symbol): string | undefined {
  const declaration = symbol.declarations?.[0]
  if (declaration === undefined) return undefined
  const statement = ts.findAncestor(declaration, ts.isImportDeclaration)
  const specifier = statement?.moduleSpecifier
  const module = specifier && ts.isStringLiteral(specifier) ? `import(${JSON.stringify(specifier.text)})` : undefined
  if (ts.isImportSpecifier(declaration)) return module && `${module}.${(declaration.propertyName ?? declaration.name).text}`
  else if (ts.isImportClause(declaration)) return module && `${module}.default`
  else if (ts.isNamespaceImport(declaration)) return module
  else if (ts.isImportEqualsDeclaration(declaration) && ts.isExternalModuleReference(declaration.moduleReference)) {
    const reference = declaration.moduleReference.expression
    return ts.isStringLiteral(reference) ? `import(${JSON.stringify(reference.text)})` : undefined
  } else return undefined
}

/**
 * A digest of what a declaration was read from (`nodes`: it and what its type is read from, see `Closure`): their
 * source as written, in file and text order, what each import they name asks for, and where each module they name
 * that isn't there would resolve (see `missingModuleAt`); with `root`, the files they're
 * in too, by their path from it, so the same text in another file (`export * from "./generated.js"` in another
 * directory) is told apart.
 */
export function readFrom(checker: ts.TypeChecker, nodes: Iterable<ts.Node>, root?: string): string {
  const ordered = [...nodes].toSorted((a, b) => textOrder(a.getSourceFile().fileName, b.getSourceFile().fileName) || a.pos - b.pos)
  const origins = new Set<string>()
  const visit = (child: ts.Node): void => {
    const symbol = ts.isIdentifier(child) ? checker.getSymbolAtLocation(child) : undefined
    const origin = symbol && symbol.flags & ts.SymbolFlags.Alias ? importOrigin(symbol) : undefined
    if (origin) origins.add(origin)
    // Where a module that isn't there would resolve (`@api` through `paths`), which configuration can change alone.
    const missing = ts.isStringLiteralLike(child) ? missingModuleAt(child) : undefined
    if (missing) origins.add(missing)
    ts.forEachChild(child, visit)
  }
  for (const node of ordered) visit(node)
  const files = root === undefined ? [] : [...new Set(ordered.map(node => path.relative(root, node.getSourceFile().fileName)))]
  const texts = ordered.map(node => node.getFullText())
  return createHash('sha256')
    .update([...files, ...texts, ...[...origins].toSorted()].join('\n'))
    .digest('hex')
    .slice(0, READ_FROM_DIGITS)
}
