// Which annotation writes a member's type. A member a mapped type makes has no declaration of its own, only the
// property it maps, whose annotation writes it only while the mapped type keeps that property's type.
import ts from 'typescript'
import {unresolvedType} from './errors.js'
import {annotation, unwrap} from './written.js'

/**
 * A type's constituents, without `undefined` for an optional member, whose optionality already says it may be
 * `undefined` (and adds or keeps it in its type): the same types for the same written type. Only a mapping that keeps
 * each property's type, or an intersection or union, gets here, and none of those drops an `undefined` and keeps the
 * member optional.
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

/** Whether a mapped type gives each property its own type: it indexes the type its keys come from by its key (`T[P]`). */
function indexesItsSource(checker: ts.TypeChecker, mapped: ts.MappedTypeNode): boolean {
  const template = mapped.type && unwrap(mapped.type)
  if (!template || !ts.isIndexedAccessTypeNode(template)) return false
  const index = unwrap(template.indexType)
  const source = mapped.typeParameter.constraint && keysOf(checker, mapped.typeParameter.constraint)
  return (
    ts.isTypeReferenceNode(index) &&
    ts.isIdentifier(index.typeName) &&
    index.typeName.text === mapped.typeParameter.name.text &&
    source !== undefined &&
    checker.getTypeFromTypeNode(source) === checker.getTypeFromTypeNode(template.objectType)
  )
}

/**
 * Where a member's type comes from: a declaration, its own or one mapped types give each property the type of
 * (`Pick`, `Omit`, `Partial`, `Readonly`), all the way back (`declared`); a mapped type that gives it a type of its own
 * (`mapped`: `{[K in keyof Base]: string}`, or `Other[K]`, another type's); or the declarations an intersection or union
 * merges (`merged`).
 */
type Source = {kind: 'declared'} | {kind: 'merged'} | {kind: 'mapped'; declaration: ts.MappedTypeNode}

function sourceOf(checker: ts.TypeChecker, symbol: ts.Symbol): Source {
  if (symbol.valueDeclaration) return {kind: 'declared'}
  const mapped = mappedFrom(symbol)
  if (!mapped) return {kind: 'merged'}
  if (!indexesItsSource(checker, mapped.declaration)) return {kind: 'mapped', declaration: mapped.declaration}
  return sourceOf(checker, mapped.origin)
}

/**
 * How a member's type (`value`) is written: the annotation that writes it, if any, and the node whose type says
 * whether an optional member writes the `undefined` its optionality adds (see `withoutOptionality`).
 */
export interface MemberWriting {
  annotation: ts.TypeNode | undefined
  optionality: ts.Node | undefined
}

/**
 * How a member's type (`value`) is written. A member with a declaration of its own is written as it annotates it. One
 * a mapped type makes has none of its own, only the property it maps, whose annotation writes it only when mapped types
 * give it that property's type (`declared`), never a type of their own, even one that happens to be the same: its
 * mapped type's template says whether it writes `undefined`. One an intersection or union merges keeps the first
 * declaration's annotation when that is its type. Even through `Pick`, a modifier can change the type (`Required` drops
 * the `undefined` an annotation writes), so it must still be the one the annotation gives. The checker gives every
 * reference that didn't resolve an error type, which can't be compared, so one of those keeps the annotation only when
 * mapped types give it the property's.
 */
export function memberWriting(checker: ts.TypeChecker, symbol: ts.Symbol, value: ts.Type): MemberWriting {
  const at = symbol.valueDeclaration ?? symbol.declarations?.[0]
  if (symbol.valueDeclaration) return {annotation: annotation(at), optionality: at}
  const source = sourceOf(checker, symbol)
  if (source.kind === 'mapped') return {annotation: undefined, optionality: source.declaration}
  const declared = annotation(at)
  if (!declared) return {annotation: undefined, optionality: at}
  const optional = (symbol.flags & ts.SymbolFlags.Optional) !== 0
  const own = constituents(value, optional)
  const written = constituents(checker.getTypeFromTypeNode(declared), optional)
  const unresolved = [...own, ...written].some(unresolvedType)
  const same = own.length === written.length && own.every((item, index) => item === written[index])
  const kept = unresolved ? source.kind === 'declared' : same
  return {annotation: kept ? declared : undefined, optionality: at}
}
