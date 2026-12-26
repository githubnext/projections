// Syntax first: how the annotation printer (`syntaxWrittenOf`, ./syntax.ts) writes the parts of a type built from
// members and signatures (type literals, parameter and type parameter lists, predicates, tuples), given how to write a
// type. A part it has no rule for is left to the checker, never approximated.
import ts from 'typescript'
import {parameterName, textOrder} from './printing.js'
import type {Write} from './syntax-nodes.js'

/** A member's name as written, a quoted one in double quotes, as the checker writes it. */
function propertyName(name: ts.PropertyName): string {
  return ts.isStringLiteral(name) ? JSON.stringify(name.text) : name.getText(name.getSourceFile())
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

/** The modifiers a type parameter is written with (`const`, `in`, `out`), as the checker writes them. */
function typeParameterModifiers(parameter: ts.TypeParameterDeclaration): string {
  return (ts.getModifiers(parameter) ?? []).map(item => `${ts.tokenToString(item.kind) ?? ''} `).join('')
}

/**
 * A signature's own type parameters as written (`<T extends Row = Row>`), their constraints and defaults as `write`
 * writes them, or nothing without any. Leaving them out would write a generic signature as one that takes no type
 * arguments, which code passing them can't call.
 */
export function typeParameterList(parameters: readonly ts.TypeParameterDeclaration[] | undefined, write: Write): string {
  if (parameters === undefined || parameters.length === 0) return ''
  const parameter = (item: ts.TypeParameterDeclaration): string => {
    const bound = item.constraint ? ` extends ${write(item.constraint)}` : ''
    const initial = item.default ? ` = ${write(item.default)}` : ''
    return `${typeParameterModifiers(item)}${item.name.text}${bound}${initial}`
  }
  return `<${parameters.map(parameter).join(', ')}>`
}

/** A signature's type parameters and parameters as written (`<T>(row: T)`). */
export function signatureHead(node: ts.SignatureDeclarationBase, write: Write): string {
  return `${typeParameterList(node.typeParameters, write)}${parameterList(node.parameters, write)}`
}

/**
 * A type predicate as written (`value is User`, `this is Box`, `asserts value`, `asserts value is User`): the checker's
 * type for the node is `boolean`, which would lose the narrowing code relies on.
 */
export function predicateText(node: ts.TypePredicateNode, write: Write): string {
  const asserts = node.assertsModifier ? 'asserts ' : ''
  const subject = ts.isThisTypeNode(node.parameterName) ? 'this' : node.parameterName.text
  return `${asserts}${subject}${node.type ? ` is ${write(node.type)}` : ''}`
}

/** Whether a constructor type is `abstract new (…) => T`. */
export const abstractConstructor = (node: ts.ConstructorTypeNode): boolean =>
  (ts.getModifiers(node) ?? []).some(item => item.kind === ts.SyntaxKind.AbstractKeyword)

/** Whether `element` has a rule for a type literal's member: any but an accessor. */
const writable = (member: ts.TypeElement): boolean =>
  ts.isPropertySignature(member) ||
  ts.isIndexSignatureDeclaration(member) ||
  ts.isMethodSignature(member) ||
  ts.isCallSignatureDeclaration(member) ||
  ts.isConstructSignatureDeclaration(member)

/** One member of a type literal (one `writable`), as written, each type in it as `write` writes it. */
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
  if (ts.isMethodSignature(member)) return `${name}${optional}${signatureHead(member, write)}: ${typed(member.type)}`
  if (ts.isCallSignatureDeclaration(member)) return `${signatureHead(member, write)}: ${typed(member.type)}`
  if (ts.isConstructSignatureDeclaration(member)) return `new ${signatureHead(member, write)}: ${typed(member.type)}`
  return member.getText(member.getSourceFile())
}

/**
 * A type literal's members, properties in text order and signatures in theirs, as the checker's object types are; nothing
 * when a member isn't `writable`, so the checker writes the whole literal rather than an approximation of it.
 */
export function typeLiteral(node: ts.TypeLiteralNode, write: Write): string | undefined {
  if (!node.members.every(writable)) return undefined
  const signature = (member: ts.TypeElement) => ts.isCallSignatureDeclaration(member) || ts.isConstructSignatureDeclaration(member)
  const members = [
    ...node.members
      .filter(member => !signature(member))
      .map(member => element(member, write))
      .toSorted(textOrder),
    ...node.members.filter(signature).map(member => element(member, write)),
  ]
  if (members.length) return `{ ${members.join('; ')} }`
  else return '{}'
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
