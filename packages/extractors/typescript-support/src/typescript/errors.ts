// The checker's error type: what it gives a name or module that didn't resolve, and an index a type has no
// signature for, which is an implicit `any` without `noImplicitAny`.
import ts from 'typescript'

/** What the checker gives an unresolved name or module, which is never published as if it were `any`. */
export const unresolvedType = (value: ts.Type): boolean =>
  Boolean(value.flags & ts.TypeFlags.Any) && Reflect.get(value, 'intrinsicName') === 'error'

/**
 * Whether an element access is an implicit `any` because what it indexes has no index signature for its key
 * (`this.args[index]` of an unconstrained `T`), which `noImplicitAny` reports (TS7053). The checker gives it its error
 * type, but when what it indexes and the key both resolve and it finds no property or index signature for the key,
 * nothing else can have failed.
 */
export function implicitIndex(checker: ts.TypeChecker, expression: ts.ElementAccessExpression): boolean {
  const indexed = checker.getTypeAtLocation(expression.expression)
  const key = checker.getTypeAtLocation(expression.argumentExpression)
  if (!unresolvedType(checker.getTypeAtLocation(expression)) || unresolvedType(indexed) || unresolvedType(key)) return false
  // A property or index signature the access finds whose own type didn't resolve is unresolved, not an implicit `any`.
  const apparent = checker.getApparentType(indexed)
  const property = key.isStringLiteral() || key.isNumberLiteral() ? checker.getPropertyOfType(apparent, String(key.value)) : undefined
  return !property && !checker.getIndexInfosOfType(apparent).length
}
