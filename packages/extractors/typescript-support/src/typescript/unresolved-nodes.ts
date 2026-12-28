// The type references and names a declaration writes that don't resolve, outside what isn't its API: function bodies
// and private members.
import ts from 'typescript'
import {unresolvedType} from './errors.js'

/** Whether an identifier names what its parent declares or accesses, rather than referring to something by itself. */
function naming(identifier: ts.Identifier): boolean {
  const parent = identifier.parent
  return (
    ('name' in parent && parent.name === identifier) ||
    (ts.isPropertyAccessExpression(parent) && parent.name === identifier) ||
    (ts.isQualifiedName(parent) && parent.right === identifier)
  )
}

/**
 * Whether an identifier names something declared, through any import alias, or `globalThis`: a namespace that
 * declares types alone (`BaseJSX` in `BaseJSX.IntrinsicElements`) has no value, so its type is the checker's error
 * type, yet it resolves.
 */
function resolves(checker: ts.TypeChecker, identifier: ts.Identifier): boolean {
  const symbol = checker.getSymbolAtLocation(identifier)
  if (!symbol) return false
  const target = symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol
  // `globalThis` is the compiler's own namespace, declared nowhere.
  const global = (target.flags & ts.SymbolFlags.Module) !== 0 && target.name === 'globalThis'
  return global || (target.declarations?.length ?? 0) > 0
}

/** Whether a node is a class member the API leaves out: `private`, or named `#private`. */
function hidden(node: ts.Node): boolean {
  if (!ts.isClassElement(node)) return false
  const isPrivate = ts.canHaveModifiers(node) && (ts.getModifiers(node) ?? []).some(item => item.kind === ts.SyntaxKind.PrivateKeyword)
  return isPrivate || (node.name !== undefined && ts.isPrivateIdentifier(node.name))
}

/** Whether a node is the body of a function-like whose return type isn't written, which its type is inferred from. */
function inferredBody(node: ts.Node): boolean {
  const parent = node.parent as ts.Node | undefined
  if (parent === undefined || !ts.isFunctionLike(parent)) return false
  const declaration = parent as ts.SignatureDeclaration & {body?: ts.Node}
  return declaration.body === node && declaration.type === undefined
}

/**
 * The type references and names in `node` that don't resolve, outside function bodies and private members; with
 * `bodies`, inside the bodies of function-likes whose return type is inferred too, as what it's inferred from.
 */
export function unresolvedNodes(checker: ts.TypeChecker, node: ts.Node, bodies = false): (ts.TypeNode | ts.Identifier)[] {
  const found: (ts.TypeNode | ts.Identifier)[] = []
  const visit = (child: ts.Node): void => {
    const reference =
      ts.isTypeReferenceNode(child) || ts.isExpressionWithTypeArguments(child) || ts.isImportTypeNode(child) || ts.isTypeQueryNode(child)
    if (hidden(child) || (ts.isBlock(child) && !(bodies && inferredBody(child)))) {
      // A function body or a private member isn't the API.
    } else if (ts.isArrowFunction(child) && !(bodies && child.type === undefined)) {
      // Nor is an arrow function's expression body.
      ts.forEachChild(child, part => (part === child.body ? undefined : visit(part)))
    } else if (reference && unresolvedType(checker.getTypeFromTypeNode(child))) {
      found.push(child)
    } else if (
      !reference &&
      ts.isIdentifier(child) &&
      !naming(child) &&
      !resolves(checker, child) &&
      unresolvedType(checker.getTypeAtLocation(child))
    ) {
      found.push(child)
    } else {
      ts.forEachChild(child, visit)
    }
  }
  visit(node)
  return found
}
