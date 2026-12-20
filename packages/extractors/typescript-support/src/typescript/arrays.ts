// The language's own arrays, as the checker recognizes them: how a type's text writes one, and the constituent fact
// that tells compatibility it is one.
import type ts from 'typescript'

/** Which of the language's own arrays a type is. */
export type ArrayKind = 'mutable' | 'readonly'
/** How each array is written: `readonly T[]` as `ReadonlyArray<T>`, as `T[]` is written `Array<T>`. */
export const ARRAY_NAMES: Record<ArrayKind, string> = {mutable: 'Array', readonly: 'ReadonlyArray'}

/**
 * The language's own array a type is, as the checker recognizes it, so a project's type named `Array` isn't one. A
 * `ReadonlyArray<T>` (`readonly T[]`) can't be written to, so it is a different type from `Array<T>`.
 */
export function arrayKind(checker: ts.TypeChecker, value: ts.Type): ArrayKind | undefined {
  if (!checker.isArrayType(value)) return undefined
  return value.getSymbol()?.name === 'ReadonlyArray' ? 'readonly' : 'mutable'
}
