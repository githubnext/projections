// Types a declaration writes by reference that the checker would resolve away: an indexed access through a named type
// (`ClientOptions['options']`) is the type at that key, which a change to any of its other members changes, though the
// declaration that names it doesn't.
import ts from 'typescript'
import {textOrder} from './printing.js'
import type {Trail} from './text.js'

/** A type node without the parentheses around it. */
export const unwrap = (node: ts.TypeNode): ts.TypeNode => (ts.isParenthesizedTypeNode(node) ? unwrap(node.type) : node)

/** What writing annotations by reference needs of the type renderer. */
export interface Renderer {
  type: (value: ts.Type, seen: Trail) => string
  /** A type's text as a union or intersection operand: a function or conditional type in parentheses. */
  operand: (text: string) => string
  /** Whether a type is written by its name (exported, or another package's), never expanded. */
  byName: (value: ts.Type) => boolean
  /**
   * A reference that didn't resolve, whose error the compiler is told to ignore, as written (`DevToolsConfig`), which
   * the checker would make `any`; nothing for any other type.
   */
  accepted: (node: ts.TypeNode, seen: Trail) => string | undefined
}

/**
 * The text of annotations written by reference: an indexed access through a type written by name, or a reference that
 * didn't resolve but the compiler accepts (`accepted`), and a union holding one (its other members as `type` writes
 * them), or nothing for any other annotation, which `type` writes. One that
 * depends on a type parameter anywhere is resolved, so an inherited member of an instantiated generic keeps its
 * arguments.
 */
export function writtenOf(checker: ts.TypeChecker, render: Renderer) {
  /** Whether any type the annotation writes depends on a type parameter (`Box<T>`, `this`). */
  const generic = (node: ts.Node): boolean =>
    (ts.isTypeNode(node) && (ts.isThisTypeNode(node) || Boolean(checker.getTypeFromTypeNode(node).flags & ts.TypeFlags.Instantiable))) ||
    (ts.forEachChild(node, child => generic(child) || undefined) ?? false)
  /** An indexed access through a type written by name, as written: `ClientOptions["options"]`. */
  const indexed = (written: ts.TypeNode, seen: Trail): string | undefined => {
    const node = unwrap(written)
    if (!ts.isIndexedAccessTypeNode(node) || !ts.isTypeReferenceNode(node.objectType)) return undefined
    const object = checker.getTypeFromTypeNode(node.objectType)
    if (!render.byName(object)) return undefined
    return `${render.type(object, seen)}[${render.type(checker.getTypeFromTypeNode(node.indexType), seen)}]`
  }
  /** A union member or whole annotation written by reference, else nothing. */
  const reference = (node: ts.TypeNode, seen: Trail): string | undefined => indexed(node, seen) ?? render.accepted(unwrap(node), seen)
  const written = (declared: ts.TypeNode | undefined, seen: Trail): string | undefined => {
    if (!declared || generic(declared)) return undefined
    const node = unwrap(declared)
    const own = reference(node, seen)
    if (own !== undefined || !ts.isUnionTypeNode(node) || !node.types.some(item => reference(item, seen) !== undefined)) return own
    return node.types
      .map(item => reference(item, seen) ?? render.operand(render.type(checker.getTypeFromTypeNode(item), seen)))
      .toSorted(textOrder)
      .join(' | ')
  }
  return {written, indexed}
}

/**
 * A member's own annotation, when it states `symbol`'s type: the annotation of the declaration `symbol` is, or of one it
 * shares its type with (an inherited member, an instantiated generic's). Nothing for a member a mapped type derives from
 * the declaration (`{ [K in keyof Hooks]: ObjectHook<Hooks[K]> }`), whose type is the mapping's, not what it maps.
 */
export function ownAnnotation(checker: ts.TypeChecker, symbol: ts.Symbol | undefined, at: ts.Node | undefined): ts.TypeNode | undefined {
  const node = annotation(at)
  const named = at && (ts.isParameter(at) || ts.isPropertySignature(at) || ts.isPropertyDeclaration(at) || ts.isMethodSignature(at))
  const name = named ? at.name : undefined
  const declared = name && checker.getSymbolAtLocation(name)
  if (!node || !symbol || !declared || declared === symbol) return node
  else if (checker.getTypeOfSymbol(declared) === checker.getTypeOfSymbol(symbol)) return node
  else return undefined
}

/**
 * A declaration's own type annotation: a parameter's, a property's, or a signature's return type. A JSDoc signature's
 * (`@overload`) is its `@return` tag, not a type, so it is none: the checker gives it.
 */
export function annotation(node: ts.Node | undefined): ts.TypeNode | undefined {
  if (!node) return undefined
  if (ts.isParameter(node) || ts.isPropertySignature(node) || ts.isPropertyDeclaration(node)) return node.type
  const type = ts.isFunctionLike(node) ? node.type : undefined
  return type && ts.isTypeNode(type) ? type : undefined
}
