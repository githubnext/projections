import ts from 'typescript'

/** A type the public API uses that didn't resolve: its name as the source writes it, and where (a compiler file name). */
export interface Unresolved {
  name: string
  file: string
  line: number
}

/** What the checker gives an unresolved name or module, which is never published as if it were `any`. */
export const unresolvedType = (value: ts.Type): boolean =>
  Boolean(value.flags & ts.TypeFlags.Any) && Reflect.get(value, 'intrinsicName') === 'error'

/** Whether an identifier names what its parent declares or accesses, rather than referring to something by itself. */
function naming(identifier: ts.Identifier): boolean {
  const parent = identifier.parent
  return (
    ('name' in parent && parent.name === identifier) ||
    (ts.isPropertyAccessExpression(parent) && parent.name === identifier) ||
    (ts.isQualifiedName(parent) && parent.right === identifier)
  )
}

/** A type node's name as written: `Missing`, `ns.Missing`, `import("pkg").Missing`, `typeof missing`. */
function written(node: ts.TypeNode, source: ts.SourceFile): string {
  if (ts.isTypeReferenceNode(node)) return node.typeName.getText(source)
  if (ts.isExpressionWithTypeArguments(node)) return node.expression.getText(source)
  return node.getText(source)
}

/**
 * The type references and names in `node` that don't resolve, outside function bodies, which aren't the API's. Where
 * none does (a type inferred from another module's), the declaration itself, so the failure still says where to look.
 */
export function unresolvedIn(checker: ts.TypeChecker, node: ts.Node): Unresolved[] {
  const source = node.getSourceFile()
  const found: Unresolved[] = []
  const at = (child: ts.Node, name: string): void => {
    found.push({name, file: source.fileName, line: source.getLineAndCharacterOfPosition(child.getStart(source)).line + 1})
  }
  const visit = (child: ts.Node): void => {
    const reference =
      ts.isTypeReferenceNode(child) || ts.isExpressionWithTypeArguments(child) || ts.isImportTypeNode(child) || ts.isTypeQueryNode(child)
    if (ts.isBlock(child)) {
      // A function body isn't the API.
    } else if (reference && unresolvedType(checker.getTypeFromTypeNode(child))) {
      at(child, written(child, source))
    } else if (!reference && ts.isIdentifier(child) && !naming(child) && unresolvedType(checker.getTypeAtLocation(child))) {
      at(child, child.text)
    } else {
      ts.forEachChild(child, visit)
    }
  }
  visit(node)
  return found
}

/** A declaration's name, for a failure that can't name the type itself. */
export function declarationName(node: ts.Node): string {
  const name = ts.forEachChild(node, child => ('name' in node && node.name === child ? child : undefined))
  return name ? name.getText(node.getSourceFile()) : ts.SyntaxKind[node.kind]
}
