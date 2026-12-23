// Which annotation writes a member's type. A member a mapped type makes has no declaration of its own, only the
// property it maps, whose annotation writes it only while the mapped type keeps that property's type.
import ts from 'typescript'
import {unresolvedType} from './errors.js'
import {annotation, unwrap} from './written.js'

/**
 * A type's constituents, without `undefined` for an optional member, whose optionality already says it may be
 * `undefined` (and adds or keeps it in its type): the same types for the same written type.
 */
const constituents = (value: ts.Type, optional: boolean): readonly ts.Type[] =>
  (value.isUnion() ? value.types : [value]).filter(item => !optional || !(item.flags & ts.TypeFlags.Undefined))

/** Whether a value is a symbol. */
const isSymbol = (value: unknown): value is ts.Symbol =>
  typeof value === 'object' &&
  value !== null &&
  typeof Reflect.get(value, 'flags') === 'number' &&
  typeof Reflect.get(value, 'escapedName') === 'string'

/** Whether a value is a syntax node. */
const isNode = (value: unknown): value is ts.Node =>
  typeof value === 'object' &&
  value !== null &&
  typeof Reflect.get(value, 'kind') === 'number' &&
  typeof Reflect.get(value, 'pos') === 'number'

/** The type a mapped type's keys come from, as written: `T` in `keyof T`, or in a key constrained to it as `Pick`'s is. */
function keysOf(checker: ts.TypeChecker, node: ts.TypeNode): ts.TypeNode | undefined {
  const keys = unwrap(node)
  if (ts.isTypeOperatorNode(keys) && keys.operator === ts.SyntaxKind.KeyOfKeyword) return keys.type
  if (!ts.isTypeReferenceNode(keys)) return undefined
  const parameter = checker.getSymbolAtLocation(keys.typeName)?.declarations?.find(ts.isTypeParameterDeclaration)
  return parameter?.constraint && keysOf(checker, parameter.constraint)
}

/** The mapped type a member is made by, and the property it maps: TypeScript keeps both on its symbol, which no public API reaches. */
function mappedFrom(symbol: ts.Symbol): {declaration: ts.MappedTypeNode; origin: ts.Symbol} | undefined {
  const links: unknown = Reflect.get(symbol, 'links')
  if (typeof links !== 'object' || links === null) return undefined
  const mapped: unknown = Reflect.get(links, 'mappedType')
  const origin: unknown = Reflect.get(links, 'syntheticOrigin')
  const declaration: unknown = typeof mapped === 'object' && mapped !== null ? Reflect.get(mapped, 'declaration') : undefined
  if (!isNode(declaration) || !ts.isMappedTypeNode(declaration) || !isSymbol(origin)) return undefined
  return {declaration, origin}
}

/**
 * Whether a member's type is the type of the property it maps: one declared there, or one a mapped type gives each
 * property by indexing the type its keys come from (`T[P]` in `Pick`, `Omit`, `Partial` and `Readonly`), all the way
 * back to a declaration. `{[K in keyof Base]: string}` gives a type of its own, and `{[K in keyof Base]: Other[K]}`
 * another type's.
 */
function keepsPropertyType(checker: ts.TypeChecker, symbol: ts.Symbol): boolean {
  if (symbol.valueDeclaration) return true
  const mapped = mappedFrom(symbol)
  const template = mapped?.declaration.type && unwrap(mapped.declaration.type)
  if (!mapped || !template || !ts.isIndexedAccessTypeNode(template) || !ts.isTypeReferenceNode(template.indexType)) return false
  const key = template.indexType.typeName
  const source = mapped.declaration.typeParameter.constraint && keysOf(checker, mapped.declaration.typeParameter.constraint)
  const indexesItsSource =
    ts.isIdentifier(key) &&
    key.text === mapped.declaration.typeParameter.name.text &&
    source !== undefined &&
    checker.getTypeFromTypeNode(source) === checker.getTypeFromTypeNode(template.objectType)
  return indexesItsSource && keepsPropertyType(checker, mapped.origin)
}

/**
 * The annotation that writes a member's type (`value`): its own declaration's. A member a mapped type makes has none of
 * its own, only the property it maps, whose annotation writes it only while the member's type is still the one that
 * annotation gives (`Pick`, `Omit`, `Partial`, `Readonly`), and not one the mapped type gives it instead
 * (`{[K in keyof Base]: string}`). The checker gives every reference that didn't resolve an error type, one of its own
 * that a union with `undefined` collapses into a shared one, so types that didn't resolve can't be compared: such a
 * member keeps the annotation only when the mapped types make its type the property's (`keepsPropertyType`).
 */
export function memberAnnotation(checker: ts.TypeChecker, symbol: ts.Symbol, value: ts.Type): ts.TypeNode | undefined {
  if (symbol.valueDeclaration) return annotation(symbol.valueDeclaration)
  const declared = annotation(symbol.declarations?.[0])
  if (!declared) return undefined
  const optional = (symbol.flags & ts.SymbolFlags.Optional) !== 0
  const own = constituents(value, optional)
  const written = constituents(checker.getTypeFromTypeNode(declared), optional)
  if ([...own, ...written].some(unresolvedType)) return keepsPropertyType(checker, symbol) ? declared : undefined
  const same = (item: ts.Type, index: number): boolean => item === written[index]
  if (own.length !== written.length || !own.every(same)) return undefined
  return declared
}
