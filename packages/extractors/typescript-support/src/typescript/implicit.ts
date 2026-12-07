// Where a type the checker couldn't give comes from: a name, value or declaration whose type an untyped module gives
// is an implicit `any`, as TypeScript types it without `noImplicitAny`.
import ts from 'typescript'
import type {UntypedModule} from './untyped.js'

/** What the checker gives an unresolved name or module, which is never published as if it were `any`. */
export const unresolvedType = (value: ts.Type): boolean =>
  Boolean(value.flags & ts.TypeFlags.Any) && Reflect.get(value, 'intrinsicName') === 'error'

/** The module specifier an alias imports from: `import`, `import x = require()`, or a JavaScript `require()`. */
function importedFrom(declaration: ts.Node): ts.StringLiteralLike | undefined {
  for (let node = declaration; !ts.isSourceFile(node); node = node.parent) {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
      const specifier: ts.Expression | undefined = node.moduleSpecifier
      return specifier !== undefined && ts.isStringLiteralLike(specifier) ? specifier : undefined
    }
    if (ts.isImportEqualsDeclaration(node)) {
      const reference = node.moduleReference
      return ts.isExternalModuleReference(reference) && ts.isStringLiteralLike(reference.expression) ? reference.expression : undefined
    }
    if (ts.isVariableDeclaration(node)) {
      const initializer = node.initializer
      return initializer &&
        ts.isCallExpression(initializer) &&
        ts.isIdentifier(initializer.expression) &&
        initializer.expression.text === 'require' &&
        initializer.arguments[0] &&
        ts.isStringLiteralLike(initializer.arguments[0])
        ? initializer.arguments[0]
        : undefined
    }
    if (ts.isStatement(node)) return undefined
  }
  return undefined
}

/** The leftmost name of an entity name or property access (`ns` of `ns.Thing`). */
function leftmost(node: ts.Node): ts.Node {
  if (ts.isQualifiedName(node)) return leftmost(node.left)
  if (ts.isPropertyAccessExpression(node)) return leftmost(node.expression)
  return node
}

/**
 * Whether a name's type comes from an untyped module: it is imported from one, or it is a variable whose annotation
 * names such a type or whose initializer is such a value.
 */
function untypedName(checker: ts.TypeChecker, name: ts.Node, untyped: UntypedModule, seen: Set<ts.Node>): boolean {
  const symbol = ts.isIdentifier(name) ? checker.getSymbolAtLocation(name) : undefined
  if (!symbol) return false
  if (symbol.flags & ts.SymbolFlags.Alias) {
    return (symbol.declarations ?? []).some(declaration => {
      const specifier = importedFrom(declaration)
      return specifier !== undefined && untyped(specifier)
    })
  }
  const declaration = symbol.valueDeclaration
  if (!declaration || !ts.isVariableDeclaration(declaration) || seen.has(declaration)) return false
  seen.add(declaration)
  if (declaration.type) return implicitAny(checker, declaration.type, untyped, seen)
  return declaration.initializer !== undefined && untypedValue(checker, declaration.initializer, untyped, seen)
}

/**
 * Whether an element access is an implicit `any` because what it indexes has no index signature for its key
 * (`this.args[index]` of an unconstrained `T`), which `noImplicitAny` reports (TS7053). The checker gives it its error
 * type, but when what it indexes and the key both resolve, nothing else can have failed.
 */
function implicitIndex(checker: ts.TypeChecker, expression: ts.ElementAccessExpression): boolean {
  return (
    unresolvedType(checker.getTypeAtLocation(expression)) &&
    !unresolvedType(checker.getTypeAtLocation(expression.expression)) &&
    !unresolvedType(checker.getTypeAtLocation(expression.argumentExpression))
  )
}

/**
 * Whether a value's type is an implicit `any`: a name from an untyped module, a member of it, what calling it gives,
 * or an element access the type it indexes has no index signature for.
 */
function untypedValue(checker: ts.TypeChecker, expression: ts.Expression, untyped: UntypedModule, seen: Set<ts.Node>): boolean {
  if (ts.isIdentifier(expression)) return untypedName(checker, expression, untyped, seen)
  if (ts.isElementAccessExpression(expression) && implicitIndex(checker, expression)) return true
  if (
    ts.isParenthesizedExpression(expression) ||
    ts.isAsExpression(expression) ||
    ts.isSatisfiesExpression(expression) ||
    ts.isNonNullExpression(expression) ||
    ts.isAwaitExpression(expression) ||
    ts.isPropertyAccessExpression(expression) ||
    ts.isElementAccessExpression(expression) ||
    ts.isCallExpression(expression) ||
    ts.isNewExpression(expression)
  ) {
    return untypedValue(checker, expression.expression, untyped, seen)
  }
  return false
}

/** Whether an unresolved type node or name is one an untyped module gives, so it is an implicit `any`. */
export function implicitAny(checker: ts.TypeChecker, node: ts.Node, untyped: UntypedModule, seen = new Set<ts.Node>()): boolean {
  if (ts.isImportTypeNode(node)) {
    return ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal) && untyped(node.argument.literal)
  }
  const name = leftmost(
    ts.isTypeReferenceNode(node)
      ? node.typeName
      : ts.isExpressionWithTypeArguments(node)
        ? node.expression
        : ts.isTypeQueryNode(node)
          ? node.exprName
          : node,
  )
  return untypedName(checker, name, untyped, seen)
}

/** The values a function body returns, outside the functions nested in it. */
function returned(body: ts.Block): ts.Expression[] {
  const found: ts.Expression[] = []
  const visit = (node: ts.Node): void => {
    if (ts.isFunctionLike(node) || ts.isClassLike(node)) return
    if (ts.isReturnStatement(node) && node.expression) found.push(node.expression)
    ts.forEachChild(node, visit)
  }
  ts.forEachChild(body, visit)
  return found
}

/**
 * Whether the type of a declaration being rendered, which the checker couldn't give, is an implicit `any` when every
 * unresolved name it writes is one (`unresolvedIn`'s `implicit`). That holds where what it writes is all its type can
 * come from: a type, or a declaration whose types are all annotated. A type inferred from a value holds it only when
 * that value comes from an untyped module: a variable's initializer, or every value a function returns. Any other
 * error type may come from elsewhere, so it isn't taken as `any`.
 */
export function implicitDeclaration(checker: ts.TypeChecker, frame: ts.Node, untyped: UntypedModule): boolean {
  const seen = new Set<ts.Node>()
  if (ts.isTypeNode(frame) || ts.isTypeAliasDeclaration(frame) || ts.isInterfaceDeclaration(frame) || ts.isTypeElement(frame)) return true
  if (ts.isVariableDeclaration(frame) || ts.isPropertyDeclaration(frame) || ts.isParameter(frame) || ts.isPropertyAssignment(frame)) {
    if ('type' in frame && frame.type) return true
    return frame.initializer !== undefined && untypedValue(checker, frame.initializer, untyped, seen)
  }
  if (ts.isShorthandPropertyAssignment(frame)) return untypedName(checker, frame.name, untyped, seen)
  if (!ts.isFunctionLike(frame)) return false
  // A parameter's type inferred from its default is its own unless the checker couldn't give it.
  const parameters = frame.parameters.every(
    parameter =>
      parameter.type !== undefined ||
      parameter.initializer === undefined ||
      !unresolvedType(checker.getTypeAtLocation(parameter)) ||
      untypedValue(checker, parameter.initializer, untyped, seen),
  )
  if (!parameters || frame.type) return parameters
  const body = 'body' in frame ? frame.body : undefined
  if (!body) return false
  if (!ts.isBlock(body)) return untypedValue(checker, body, untyped, seen)
  const values = returned(body)
  return values.length > 0 && values.every(value => untypedValue(checker, value, untyped, seen))
}
