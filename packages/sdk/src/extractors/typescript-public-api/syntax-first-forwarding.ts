// Syntax first, what a CommonJS `export =` forwards: a module that didn't resolve, which it stands for as `export *`
// would, or a module of its own that forwards in turn.
import type * as TypeScript from 'typescript'

/**
 * The module an `export =` forwards, where it names an import of a module that didn't resolve, or a member of one
 * (`import Lib = require("dep")`, `import * as Lib from "dep"`, `import {Lib} from "dep"`, `export = D.Lib`): its
 * specifier as written. Nothing for any other.
 */
export function forwardedModule(
  ts: typeof TypeScript,
  checker: TypeScript.TypeChecker,
  statement: TypeScript.ExportAssignment,
): TypeScript.StringLiteral | undefined {
  // The name it starts from (`Lib` in `D.Lib`), as imported.
  let leftmost: TypeScript.Expression = statement.expression
  while (ts.isPropertyAccessExpression(leftmost)) leftmost = leftmost.expression
  if (!ts.isIdentifier(leftmost)) return undefined
  const declaration = checker.getSymbolAtLocation(leftmost)?.declarations?.[0]
  let specifier: TypeScript.Expression | undefined
  if (declaration && ts.isImportEqualsDeclaration(declaration) && ts.isExternalModuleReference(declaration.moduleReference)) {
    specifier = declaration.moduleReference.expression
  } else if (declaration && (ts.isNamespaceImport(declaration) || ts.isImportClause(declaration) || ts.isImportSpecifier(declaration))) {
    specifier = ts.findAncestor(declaration, ts.isImportDeclaration)?.moduleSpecifier
  }
  if (specifier === undefined || !ts.isStringLiteral(specifier) || checker.getSymbolAtLocation(specifier)) return undefined
  else return specifier
}

/** The module of its own an `export =` forwards whole (`export = D` for `import D = require("./bridge.cjs")`), if it resolved. */
export function forwardedOwn(
  ts: typeof TypeScript,
  checker: TypeScript.TypeChecker,
  statement: TypeScript.ExportAssignment,
): TypeScript.Symbol | undefined {
  const declaration = ts.isIdentifier(statement.expression)
    ? checker.getSymbolAtLocation(statement.expression)?.declarations?.[0]
    : undefined
  const specifier = declaration && importedModule(ts, declaration)
  return specifier ? checker.getSymbolAtLocation(specifier) : undefined
}

/** The module a whole-module import names (`import D = require("x")`, `import * as D from "x"`), or nothing. */
function importedModule(ts: typeof TypeScript, declaration: TypeScript.Declaration): TypeScript.Expression | undefined {
  if (ts.isImportEqualsDeclaration(declaration) && ts.isExternalModuleReference(declaration.moduleReference)) {
    return declaration.moduleReference.expression
  } else if (ts.isNamespaceImport(declaration)) return ts.findAncestor(declaration, ts.isImportDeclaration)?.moduleSpecifier
  else return undefined
}
