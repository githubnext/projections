// Types a declaration writes by reference that the checker would resolve away: an indexed access through a named type
// (`ClientOptions['options']`) is the type at that key, which a change to any of its other members changes, though the
// declaration that names it doesn't.
import ts from 'typescript'
import {textOrder} from './printing.js'
import type {Trail} from './text.js'

/** Whether a type depends on a type parameter, so writing it by its node would lose an instantiation's arguments. */
const generic = (value: ts.Type): boolean => Boolean(value.flags & ts.TypeFlags.Instantiable)

/**
 * The text of annotations written by reference, for a `type` renderer: an indexed access through a named type, and a
 * union holding one (its other members by `type`), or nothing for any other annotation, which `type` writes.
 */
export function writtenOf(checker: ts.TypeChecker, type: (value: ts.Type, seen: Trail) => string) {
  /** An indexed access through a named, non-generic type, as written: `ClientOptions["options"]`. */
  const indexed = (node: ts.TypeNode, seen: Trail): string | undefined => {
    if (ts.isParenthesizedTypeNode(node)) return indexed(node.type, seen)
    if (!ts.isIndexedAccessTypeNode(node) || !ts.isTypeReferenceNode(node.objectType)) return undefined
    const object = checker.getTypeFromTypeNode(node.objectType)
    const key = checker.getTypeFromTypeNode(node.indexType)
    if (generic(object) || generic(key) || generic(checker.getTypeFromTypeNode(node))) return undefined
    return `${type(object, seen)}[${type(key, seen)}]`
  }
  const written = (node: ts.TypeNode | undefined, seen: Trail): string | undefined => {
    if (!node) return undefined
    const own = indexed(node, seen)
    if (own !== undefined || !ts.isUnionTypeNode(node) || !node.types.some(item => indexed(item, seen) !== undefined)) return own
    return node.types
      .map(item => indexed(item, seen) ?? type(checker.getTypeFromTypeNode(item), seen))
      .toSorted(textOrder)
      .join(' | ')
  }
  return {written, indexed}
}

/** A declaration's own type annotation: a parameter's, a property's, or a signature's return type. */
export function annotation(node: ts.Node | undefined): ts.TypeNode | undefined {
  if (!node) return undefined
  if (ts.isParameter(node) || ts.isPropertySignature(node) || ts.isPropertyDeclaration(node)) return node.type
  return ts.isFunctionLike(node) ? node.type : undefined
}
