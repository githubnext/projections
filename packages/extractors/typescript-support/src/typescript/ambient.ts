// Ambient declarations a program lacks. A types package that isn't installed (`@types/node`, listed in a tsconfig's
// `types`, referenced with `/// <reference types>`, or declared by a manifest whose `@types` TypeScript would include),
// or a module that doesn't resolve, which may augment others (`declare module "express" { … }`, `declare global`),
// removes what it adds, such as `Error.captureStackTrace`, and leaves no name that didn't resolve to mark. So the
// extraction records what's missing (`metadata.missingAmbient`), and each declaration it could have added to records
// what it reaches that can be added to (`contract.native.ambient`): a comparison of two revisions missing different
// things can't tell such a declaration's change from the environment's
// (docs/design/typescript-public-api-syntax-first.md#ambient-types).
import ts from 'typescript'
import {openBases, openSymbol} from './open-bases.js'
import {openName} from './open-references.js'

/** What a declaration whose type is inferred records it reaches: its type may depend on any declaration's overloads. */
export const INFERRED = '<inferred>'

/** Whether an expression is a literal (`1`, `-1`, `'a'`, `true`, `null`), whose type nothing ambient changes. */
function literal(node: ts.Expression): boolean {
  if (ts.isPrefixUnaryExpression(node)) return literal(node.operand)
  else if (ts.isAsExpression(node) && ts.isConstTypeReference(node.type)) return literal(node.expression)
  else {
    return (
      ts.isLiteralExpression(node) ||
      node.kind === ts.SyntaxKind.TrueKeyword ||
      node.kind === ts.SyntaxKind.FalseKeyword ||
      node.kind === ts.SyntaxKind.NullKeyword
    )
  }
}

/** Whether a function-like node declares its whole type: every parameter's and its return's. */
const annotated = (node: ts.SignatureDeclaration): boolean =>
  node.type !== undefined && node.parameters.every(item => item.type !== undefined)

/**
 * Whether the type a declaration gives is inferred rather than written, so it may depend on overloads and members an
 * ambient declaration adds (`setTimeout`'s return type with `@types/node` and without): a variable, property or
 * parameter without an annotation, unless its initializer is a literal or a function that writes its own, a function or accessor
 * without a return type, and a default export of an expression.
 */
export function inferredType(node: ts.Node): boolean {
  if (ts.isBindingElement(node)) {
    // A destructured name's type is what its declaration's initializer gives it, unless the declaration annotates it.
    const declaration = ts.findAncestor(node, ts.isVariableDeclaration)
    return declaration !== undefined && declaration.type === undefined && declaration.initializer !== undefined
  } else if (ts.isVariableDeclaration(node) || ts.isPropertyDeclaration(node) || ts.isParameter(node)) {
    const {initializer} = node
    if (node.type !== undefined || initializer === undefined || literal(initializer)) return false
    else if (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer)) return !annotated(initializer)
    else return true
  } else if (ts.isConstructorDeclaration(node)) {
    return node.parameters.some(inferredType)
  } else if (ts.isFunctionDeclaration(node) || ts.isMethodDeclaration(node) || ts.isGetAccessorDeclaration(node)) {
    // A parameter's type is inferred from its default where it writes none.
    return (node.type === undefined && node.body !== undefined) || node.parameters.some(inferredType)
  } else if (ts.isExportAssignment(node)) return true
  else return false
}

/**
 * Whether something missing is the package's own (`import("./src/generated.js")`, a `paths` alias recorded by where it
 * leads, `#gen`, `path "src/env.d.ts"`), which may add to its modules.
 */
export const missingOwn = (missing: readonly string[]): boolean =>
  missing.some(name => name.startsWith('import("./') || name.startsWith('import("#') || name.startsWith('path '))

/**
 * What a declaration reaches that an ambient types package or module that isn't there could add to, in text order: its
 * own name, where another file can add to it (a re-exported `Request`), and the names of what its bases reach that
 * another file can add to (`Error`, `Request`; see `openBases`), for a class, interface or alias; {@link INFERRED} where
 * its type is inferred. With `own`, something missing is the package's own, which can add to its own declarations too.
 */
export function ambientReach(
  checker: ts.TypeChecker,
  symbol: ts.Symbol | undefined,
  declaration: ts.Node | undefined,
  own = false,
): string[] {
  const shaped = symbol !== undefined && (symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Interface | ts.SymbolFlags.TypeAlias)) !== 0
  const itself = shaped && openSymbol(checker, symbol, own) ? [openName(symbol)] : []
  const bases = shaped ? openBases(checker, symbol, own).map(item => item.name) : []
  const inferred = declaration !== undefined && inferredType(declaration) ? [INFERRED] : []
  return [...new Set([...itself, ...bases, ...inferred])].toSorted()
}
