// Syntax first: what the annotation printer (`syntaxWrittenOf`, ./syntax.ts) reads from type nodes alone, and how it
// writes the parts of a type built from members (type literals, parameter lists, tuples) given how to write a type.
import ts from 'typescript'
import {importedModule, parameterName, textOrder} from './printing.js'
import {unresolvedType} from './errors.js'

/** How the printer writes one type node: from its syntax, or as the checker gives it. */
export type Write = (node: ts.TypeNode) => string

/** Whether a type node is a function, constructor or conditional type: one a union, intersection or array groups. */
export const loose = (node: ts.TypeNode): boolean =>
  ts.isFunctionTypeNode(node) || ts.isConstructorTypeNode(node) || ts.isConditionalTypeNode(node) || ts.isInferTypeNode(node)

/** Whether a type node binds looser than a postfix `[]` or `[K]`: a union, intersection, type operator or `loose` one. */
export const looserThanPostfix = (node: ts.TypeNode): boolean =>
  loose(node) || ts.isUnionTypeNode(node) || ts.isIntersectionTypeNode(node) || ts.isTypeOperatorNode(node)

/** Whether a type node uses the type of a value (`typeof schema`) anywhere in it. */
export const usesValue = (node: ts.Node): boolean =>
  ts.isTypeQueryNode(node) || (ts.forEachChild(node, child => usesValue(child) || undefined) ?? false)

/**
 * Whether a type is computed from a value's type (`Static<typeof schema>`, `(typeof NAMES)[number]`, `keyof typeof
 * tokens`): a generic's arguments, an indexed access or a type operator over one. Syntax can't evaluate it.
 */
export function computedFromValue(node: ts.TypeNode): boolean {
  const computed =
    ts.isIndexedAccessTypeNode(node) ||
    ts.isTypeOperatorNode(node) ||
    ((ts.isTypeReferenceNode(node) || ts.isExpressionWithTypeArguments(node)) && node.typeArguments !== undefined)
  return computed && usesValue(node)
}

/** Whether a type literal has a member keyed by a value (`[attribute]: string`), whose key only the checker knows. */
export const keyedByValue = (node: ts.TypeNode): boolean =>
  ts.isTypeLiteralNode(node) && node.members.some(member => member.name !== undefined && ts.isComputedPropertyName(member.name))

/**
 * Whether a type node written before a postfix `[]` or `[K]` is grouped: always where it binds looser (a union, a
 * function type), never where the printer writes it from its syntax as one that binds as tightly (an indexed access, a
 * tuple, a type literal, an array, a literal), whatever type it stands for; else (the checker's text) nothing, so the
 * text decides.
 */
export function groupedBeforePostfix(node: ts.TypeNode): boolean | undefined {
  if (looserThanPostfix(node)) return true
  const tight =
    ts.isIndexedAccessTypeNode(node) ||
    ts.isTupleTypeNode(node) ||
    ts.isTypeLiteralNode(node) ||
    ts.isArrayTypeNode(node) ||
    ts.isLiteralTypeNode(node)
  if (tight && !computedFromValue(node) && !keyedByValue(node)) return false
  else return undefined
}

/** The type alias whose whole right-hand side `node` is (through parentheses), if any. */
export function aliasOf(node: ts.TypeNode): ts.TypeAliasDeclaration | undefined {
  let top: ts.Node = node
  while (ts.isParenthesizedTypeNode(top.parent)) top = top.parent
  return ts.isTypeAliasDeclaration(top.parent) ? top.parent : undefined
}

/** A literal type's text: a string as JSON writes it, any other literal as written. */
export function literalText(node: ts.LiteralTypeNode): string {
  const {literal} = node
  if (ts.isStringLiteral(literal) || ts.isNoSubstitutionTemplateLiteral(literal)) return JSON.stringify(literal.text)
  return literal.getText(node.getSourceFile())
}

/** A keyword type's text (`string`, `never`), or nothing for another node. */
export function keywordText(node: ts.TypeNode): string | undefined {
  if (ts.isThisTypeNode(node)) return 'this'
  else if (node.kind >= ts.SyntaxKind.FirstKeyword && node.kind <= ts.SyntaxKind.LastKeyword) return ts.tokenToString(node.kind)
  else return undefined
}

/** What a name refers to, through import aliases; nothing when it doesn't resolve to a declaration. */
export function targetOf(checker: ts.TypeChecker, name: ts.Node): ts.Symbol | undefined {
  const found = checker.getSymbolAtLocation(name)
  const symbol = found && found.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(found) : found
  if (symbol?.declarations === undefined || symbol.declarations.length === 0) return undefined
  else return symbol
}

/** Text the checker writes for a type by its name alone (`Options`, `API.Left`, `Box<string | number>`). */
export const NAMED = /^[\w$.]+(?:<.*>)?$/u

/** An entity name (`Options`, `api.Options`, `api.v1.Options`) as code writes it, whatever its spacing in the source. */
export function entityText(name: ts.Node): string {
  if (ts.isIdentifier(name) || ts.isPrivateIdentifier(name)) return name.text
  if (ts.isQualifiedName(name)) return `${entityText(name.left)}.${name.right.text}`
  if (ts.isPropertyAccessExpression(name)) return `${entityText(name.expression)}.${name.name.text}`
  return name.getText(name.getSourceFile())
}

/** A member's name as written, a quoted one in double quotes, as the checker writes it. */
function propertyName(name: ts.PropertyName): string {
  return ts.isStringLiteral(name) ? JSON.stringify(name.text) : name.getText(name.getSourceFile())
}

/** A module an import type names, as written, a host path by its module (`importedModule`'s rule). */
export function importTypeText(node: ts.ImportTypeNode, args: string): string {
  const argument = ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal) ? node.argument.literal.text : ''
  const qualifier = node.qualifier ? `.${entityText(node.qualifier)}` : ''
  return `${node.isTypeOf ? 'typeof ' : ''}import(${JSON.stringify(importedModule(argument))})${qualifier}${args}`
}

/** A parameter list as written, each parameter's type as `write` writes it; an untyped one is `any`. */
export function parameterList(items: readonly ts.ParameterDeclaration[], write: Write): string {
  const parameter = (item: ts.ParameterDeclaration): string => {
    const optional = item.questionToken !== undefined || item.initializer !== undefined
    const type = item.type ? write(item.type) : 'any'
    // A destructured parameter by its pattern as the printer writes it, whatever the source's spacing.
    return `${item.dotDotDotToken ? '...' : ''}${parameterName(item.name)}${optional ? '?' : ''}: ${type}`
  }
  return `(${items.map(parameter).join(', ')})`
}

/** One member of a type literal, as written, each type in it as `write` writes it. */
function element(member: ts.TypeElement, write: Write): string {
  const modifiers = ts.canHaveModifiers(member) ? (ts.getModifiers(member) ?? []) : []
  const readonly = modifiers.some(item => item.kind === ts.SyntaxKind.ReadonlyKeyword) ? 'readonly ' : ''
  const optional = member.questionToken ? '?' : ''
  const name = member.name ? propertyName(member.name) : ''
  const typed = (type: ts.TypeNode | undefined): string => (type ? write(type) : 'any')
  if (ts.isPropertySignature(member)) return `${readonly}${name}${optional}: ${typed(member.type)}`
  if (ts.isIndexSignatureDeclaration(member)) {
    return `${readonly}${parameterList(member.parameters, write).replace(/^\((.*)\)$/u, '[$1]')}: ${write(member.type)}`
  }
  if (ts.isMethodSignature(member)) return `${name}${optional}${parameterList(member.parameters, write)}: ${typed(member.type)}`
  if (ts.isCallSignatureDeclaration(member)) return `${parameterList(member.parameters, write)}: ${typed(member.type)}`
  if (ts.isConstructSignatureDeclaration(member)) return `new ${parameterList(member.parameters, write)}: ${typed(member.type)}`
  return member.getText(member.getSourceFile())
}

/** A type literal's members, properties in text order and signatures in theirs, as the checker's object types are. */
export function typeLiteral(node: ts.TypeLiteralNode, write: Write): string {
  const signature = (member: ts.TypeElement) => ts.isCallSignatureDeclaration(member) || ts.isConstructSignatureDeclaration(member)
  const members = [
    ...node.members
      .filter(member => !signature(member))
      .map(member => element(member, write))
      .toSorted(textOrder),
    ...node.members.filter(signature).map(member => element(member, write)),
  ]
  return members.length ? `{ ${members.join('; ')} }` : '{}'
}

/** A tuple's element as written: named, optional or rest; `postfix` writes a type a `?` follows. */
export function tupleElement(node: ts.TypeNode, write: Write, postfix: Write): string {
  if (ts.isNamedTupleMember(node)) {
    return `${node.dotDotDotToken ? '...' : ''}${node.name.text}${node.questionToken ? '?' : ''}: ${write(node.type)}`
  }
  if (ts.isOptionalTypeNode(node)) return `${postfix(node.type)}?`
  if (ts.isRestTypeNode(node)) return `...${write(node.type)}`
  return write(node)
}

/**
 * A union's members as the compiler keeps them: one none of whose types is left in the union, because another member
 * absorbs it (`"baseline"` beside `string`), is left out. Every member is kept where a type didn't resolve, since then
 * what absorbs what can't be told.
 */
export function survivingMembers(node: ts.UnionTypeNode, typeOf: (node: ts.TypeNode) => ts.Type): readonly ts.TypeNode[] {
  const whole = typeOf(node)
  if (!whole.isUnion()) return node.types
  const left = new Set(whole.types)
  const parts = node.types.map(member => {
    const value = typeOf(member)
    return value.isUnion() ? value.types : [value]
  })
  if (parts.some(types => types.some(unresolvedType))) return node.types
  const kept = node.types.filter((_, index) => parts[index]?.some(type => left.has(type)) === true)
  if (kept.length > 0) return kept
  else return node.types
}
