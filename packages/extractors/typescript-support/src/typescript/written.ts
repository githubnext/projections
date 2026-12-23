// Types a declaration writes by reference that the checker would resolve away: an indexed access through a named type
// (`ClientOptions['options']`) is the type at that key, which a change to any of its other members changes, though the
// declaration that names it doesn't.
import ts from 'typescript'
import {unresolvedType} from './errors.js'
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

/** A declaration's own type annotation: a parameter's, a property's, or a signature's return type. */
export function annotation(node: ts.Node | undefined): ts.TypeNode | undefined {
  if (!node) return undefined
  if (ts.isParameter(node) || ts.isPropertySignature(node) || ts.isPropertyDeclaration(node)) return node.type
  return ts.isFunctionLike(node) ? node.type : undefined
}

/**
 * A type's constituents, without `undefined` for an optional member, whose optionality already says it may be
 * `undefined` (and adds or keeps it in its type): the same types for the same written type.
 */
const constituents = (value: ts.Type, optional: boolean): readonly ts.Type[] =>
  (value.isUnion() ? value.types : [value]).filter(item => !optional || !(item.flags & ts.TypeFlags.Undefined))

/** Whether a value is a syntax node. */
const isNode = (value: unknown): value is ts.Node =>
  typeof value === 'object' &&
  value !== null &&
  typeof Reflect.get(value, 'kind') === 'number' &&
  typeof Reflect.get(value, 'pos') === 'number'

/**
 * Whether a member is made by a mapped type that gives each property its own type, an indexed access by the mapped key
 * (`T[P]` in `Pick`, `Omit`, `Partial` and `Readonly`), rather than a type of its own (`{[K in keyof Base]: string}`).
 * TypeScript keeps the mapped type on the member's symbol, where no public API reaches it.
 */
function keepsPropertyTypes(symbol: ts.Symbol): boolean {
  const links: unknown = Reflect.get(symbol, 'links')
  const mapped: unknown = typeof links === 'object' && links !== null ? Reflect.get(links, 'mappedType') : undefined
  const declaration: unknown = typeof mapped === 'object' && mapped !== null ? Reflect.get(mapped, 'declaration') : undefined
  if (!isNode(declaration) || !ts.isMappedTypeNode(declaration) || !declaration.type) return false
  const template = unwrap(declaration.type)
  if (!ts.isIndexedAccessTypeNode(template) || !ts.isTypeReferenceNode(template.indexType)) return false
  const key = template.indexType.typeName
  return ts.isIdentifier(key) && key.text === declaration.typeParameter.name.text
}

/**
 * The annotation that writes a member's type (`value`): its own declaration's. A member a mapped type makes has none of
 * its own, only the property it maps, whose annotation writes it only while the member's type is still the one that
 * annotation gives (`Pick`, `Omit`, `Partial`, `Readonly`), and not one the mapped type gives it instead
 * (`{[K in keyof Base]: string}`). The checker gives every reference that didn't resolve an error type, which a union
 * with `undefined` collapses into one, so error types count as the same only through a mapping that keeps each
 * property's type, where the member's is the property's.
 */
export function memberAnnotation(checker: ts.TypeChecker, symbol: ts.Symbol, value: ts.Type): ts.TypeNode | undefined {
  if (symbol.valueDeclaration) return annotation(symbol.valueDeclaration)
  const declared = annotation(symbol.declarations?.[0])
  if (!declared) return undefined
  const optional = (symbol.flags & ts.SymbolFlags.Optional) !== 0
  const own = constituents(value, optional)
  const written = constituents(checker.getTypeFromTypeNode(declared), optional)
  const kept = keepsPropertyTypes(symbol)
  const same = (item: ts.Type, index: number): boolean => {
    const other = written[index]
    return item === other || (kept && other !== undefined && unresolvedType(item) && unresolvedType(other))
  }
  if (own.length !== written.length || !own.every(same)) return undefined
  return declared
}
