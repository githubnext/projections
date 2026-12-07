// The checker's error type: what it gives a name or module that didn't resolve, and an index a type has no
// signature for, which is an implicit `any` without `noImplicitAny`.
import ts from 'typescript'

/** What the checker gives an unresolved name or module, which is never published as if it were `any`. */
export const unresolvedType = (value: ts.Type): boolean =>
  Boolean(value.flags & ts.TypeFlags.Any) && Reflect.get(value, 'intrinsicName') === 'error'

/**
 * Whether an element access is an implicit `any` because what it indexes has no index signature for its key
 * (`this.args[index]` of an unconstrained `T`), which `noImplicitAny` reports (TS7053). The checker gives it its error
 * type, but when what it indexes and the key both resolve, the key is a `string`, `number` or `symbol` rather than a
 * literal or unique symbol naming a property, and no index signature applies to it, nothing else can have failed.
 */
export function implicitIndex(checker: ts.TypeChecker, expression: ts.ElementAccessExpression): boolean {
  const indexed = checker.getTypeAtLocation(expression.expression)
  const key = checker.getTypeAtLocation(expression.argumentExpression)
  if (!unresolvedType(checker.getTypeAtLocation(expression)) || unresolvedType(indexed) || unresolvedType(key)) return false
  const keys = key.isUnion() ? key.types : [key]
  const WIDE = ts.TypeFlags.String | ts.TypeFlags.Number | ts.TypeFlags.ESSymbol
  if (!keys.every(item => item.flags & WIDE)) return false
  // A signature that applies to the key, whose own type didn't resolve, is unresolved rather than an implicit `any`.
  return !checker.getIndexInfosOfType(checker.getApparentType(indexed)).some(info => applies(info.keyType, keys))
}

/** Whether an index signature keyed by `signature` applies to keys of these types (a `string` one to numbers too). */
function applies(signature: ts.Type, keys: readonly ts.Type[]): boolean {
  if (!(signature.flags & (ts.TypeFlags.String | ts.TypeFlags.Number | ts.TypeFlags.ESSymbol))) return true
  return keys.some(key =>
    signature.flags & ts.TypeFlags.String
      ? Boolean(key.flags & (ts.TypeFlags.String | ts.TypeFlags.Number))
      : Boolean(key.flags & signature.flags & (ts.TypeFlags.Number | ts.TypeFlags.ESSymbol)),
  )
}
