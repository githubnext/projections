// Syntax first: the text of a type annotation from the syntax the declaration writes, the checker resolving only the
// names in it (docs/design/typescript-public-api-syntax-first.md). A name that doesn't resolve is written as written
// and recorded, never failing the extraction.
import ts from 'typescript'
import {importedModule, textOrder} from './printing.js'
import {unresolvedType} from './errors.js'
import type {Trail} from './text.js'
import {unwrap} from './written.js'

/** What writing an annotation from its syntax needs of the type renderer (syntax first). */
export interface SyntaxRenderer {
  /** A type's text as the checker gives it: what syntax can't say, a type parameter's or a declaration this package hides. */
  type: (value: ts.Type, seen: Trail) => string
  /** Whether a symbol is always spelled by its name: exported, a declaration file's, or another package's. */
  spelled: (symbol: ts.Symbol) => boolean
  /** The name a symbol `spelled` is spelled by: its own, or by its namespace's (`API.Left`). */
  nameOf: (symbol: ts.Symbol) => string
  /** Record a name an annotation writes that didn't resolve, where it is written. */
  unresolved: (node: ts.Node, name: string) => void
}

/** Whether a type node is a function, constructor or conditional type: one a union, intersection or array groups. */
const loose = (node: ts.TypeNode): boolean =>
  ts.isFunctionTypeNode(node) || ts.isConstructorTypeNode(node) || ts.isConditionalTypeNode(node) || ts.isInferTypeNode(node)

/** Whether a type node binds looser than a postfix `[]` or `[K]`: a union, intersection, type operator or `loose` one. */
const looserThanPostfix = (node: ts.TypeNode): boolean =>
  loose(node) || ts.isUnionTypeNode(node) || ts.isIntersectionTypeNode(node) || ts.isTypeOperatorNode(node)

/** A literal type's text: a string as JSON writes it, any other literal as written. */
function literalText(node: ts.LiteralTypeNode, source: ts.SourceFile): string {
  const {literal} = node
  if (ts.isStringLiteral(literal) || ts.isNoSubstitutionTemplateLiteral(literal)) return JSON.stringify(literal.text)
  return literal.getText(source)
}

/** A module an import type names, as written, a host path by its module (`importedModule`'s rule). */
function importTypeText(node: ts.ImportTypeNode, source: ts.SourceFile, args: string): string {
  const argument = ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal) ? node.argument.literal.text : ''
  const module = importedModule(argument)
  const qualifier = node.qualifier ? `.${node.qualifier.getText(source)}` : ''
  return `${node.isTypeOf ? 'typeof ' : ''}import(${JSON.stringify(module)})${qualifier}${args}`
}

/**
 * Syntax first: an annotation's text from the syntax the declaration writes, each name in it resolved by the checker.
 * A name that resolves to a type spelled by name is written by that name (so an import alias reads as what it
 * imports); any other (a type parameter, an enum member, a declaration this package hides) is the checker's text, as
 * `type` writes it. A name that doesn't resolve is written as the declaration writes it and recorded (`unresolved`),
 * never failing. Union members are written in text order, as the checker's are. An annotation that depends on a type
 * parameter is nothing here, so the checker writes it: an inherited member of an instantiated generic keeps its
 * arguments. So is one this printer has no syntax rule for (a conditional, mapped or template literal type).
 */
export function syntaxWrittenOf(checker: ts.TypeChecker, render: SyntaxRenderer) {
  const typeOf = (node: ts.TypeNode): ts.Type =>
    ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node)
  const generic = (node: ts.Node): boolean =>
    (ts.isTypeNode(node) && (ts.isThisTypeNode(node) || Boolean(typeOf(node).flags & ts.TypeFlags.Instantiable))) ||
    (ts.forEachChild(node, child => generic(child) || undefined) ?? false)
  const resolved = (node: ts.TypeNode, seen: Trail): string => render.type(checker.getTypeFromTypeNode(node), seen)
  const typeArguments = (nodes: readonly ts.TypeNode[] | undefined, seen: Trail): string =>
    nodes !== undefined && nodes.length > 0 ? `<${nodes.map(item => write(item, seen)).join(', ')}>` : ''
  /** A name written by reference (`Options`, `api.Options<T>`, `extends Base`), as the rule above writes it. */
  const reference = (node: ts.TypeNode, name: ts.Node, args: readonly ts.TypeNode[] | undefined, seen: Trail): string => {
    // A heritage clause's base is an expression (`extends mixin(Base)`), whose type is the checker's at its location.
    const value = typeOf(node)
    if (unresolvedType(value)) {
      const text = name.getText(node.getSourceFile())
      render.unresolved(node, text)
      return `${text}${typeArguments(args, seen)}`
    }
    const found = checker.getSymbolAtLocation(name)
    const symbol = found && found.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(found) : found
    if (symbol === undefined || !render.spelled(symbol)) return render.type(value, seen)
    else return `${render.nameOf(symbol)}${typeArguments(args, seen)}`
  }
  const parameter = (item: ts.ParameterDeclaration, seen: Trail): string => {
    const source = item.getSourceFile()
    const optional = item.questionToken !== undefined || item.initializer !== undefined
    const type = item.type ? write(item.type, seen) : 'any'
    return `${item.dotDotDotToken ? '...' : ''}${item.name.getText(source)}${optional ? '?' : ''}: ${type}`
  }
  const parameters = (items: readonly ts.ParameterDeclaration[], seen: Trail): string =>
    `(${items.map(item => parameter(item, seen)).join(', ')})`
  const element = (member: ts.TypeElement, seen: Trail): string => {
    const source = member.getSourceFile()
    const modifiers = ts.canHaveModifiers(member) ? (ts.getModifiers(member) ?? []) : []
    const readonly = modifiers.some(item => item.kind === ts.SyntaxKind.ReadonlyKeyword) ? 'readonly ' : ''
    const optional = member.questionToken ? '?' : ''
    const name = member.name ? member.name.getText(source) : ''
    if (ts.isPropertySignature(member)) return `${readonly}${name}${optional}: ${member.type ? write(member.type, seen) : 'any'}`
    if (ts.isIndexSignatureDeclaration(member)) {
      const [key] = member.parameters
      const keyText = key ? `${key.name.getText(source)}: ${key.type ? write(key.type, seen) : 'any'}` : ''
      return `${readonly}[${keyText}]: ${write(member.type, seen)}`
    }
    if (ts.isMethodSignature(member) || ts.isCallSignatureDeclaration(member) || ts.isConstructSignatureDeclaration(member)) {
      const prefix = ts.isConstructSignatureDeclaration(member) ? 'new ' : `${name}${optional}`
      return `${prefix}${parameters(member.parameters, seen)}: ${member.type ? write(member.type, seen) : 'any'}`
    }
    return member.getText(source)
  }
  /** A type literal's members, properties in text order and signatures in theirs, as the checker's object types are. */
  const literal = (node: ts.TypeLiteralNode, seen: Trail): string => {
    const signature = (member: ts.TypeElement) => ts.isCallSignatureDeclaration(member) || ts.isConstructSignatureDeclaration(member)
    const members = [
      ...node.members
        .filter(member => !signature(member))
        .map(member => element(member, seen))
        .toSorted(textOrder),
      ...node.members.filter(signature).map(member => element(member, seen)),
    ]
    return members.length ? `{ ${members.join('; ')} }` : '{}'
  }
  const operand = (node: ts.TypeNode, seen: Trail): string => {
    const inner = unwrap(node)
    const text = write(inner, seen)
    return loose(inner) ? `(${text})` : text
  }
  const postfix = (node: ts.TypeNode, seen: Trail): string => {
    const inner = unwrap(node)
    const text = write(inner, seen)
    return looserThanPostfix(inner) ? `(${text})` : text
  }
  const tupleElement = (node: ts.TypeNode, seen: Trail): string => {
    if (ts.isNamedTupleMember(node)) {
      return `${node.dotDotDotToken ? '...' : ''}${node.name.text}${node.questionToken ? '?' : ''}: ${write(node.type, seen)}`
    }
    if (ts.isOptionalTypeNode(node)) return `${postfix(node.type, seen)}?`
    if (ts.isRestTypeNode(node)) return `...${write(node.type, seen)}`
    return write(node, seen)
  }
  /** Each kind of type node this printer writes from its syntax, by kind; any other is the checker's (`resolved`). */
  function write(written: ts.TypeNode, seen: Trail): string {
    const node = unwrap(written)
    const source = node.getSourceFile()
    const keyword = ts.tokenToString(node.kind)
    if (keyword !== undefined && node.kind >= ts.SyntaxKind.FirstKeyword && node.kind <= ts.SyntaxKind.LastKeyword) return keyword
    if (ts.isThisTypeNode(node)) return 'this'
    if (ts.isLiteralTypeNode(node)) return literalText(node, source)
    if (ts.isTypeReferenceNode(node)) return reference(node, node.typeName, node.typeArguments, seen)
    if (ts.isExpressionWithTypeArguments(node)) return reference(node, node.expression, node.typeArguments, seen)
    if (ts.isImportTypeNode(node) || ts.isTypeQueryNode(node)) {
      if (!unresolvedType(checker.getTypeFromTypeNode(node))) return resolved(node, seen)
      const text = ts.isImportTypeNode(node) ? importTypeText(node, source, typeArguments(node.typeArguments, seen)) : node.getText(source)
      render.unresolved(node, text)
      return text
    }
    if (ts.isArrayTypeNode(node)) return `${postfix(node.elementType, seen)}[]`
    if (ts.isTupleTypeNode(node)) return `[${node.elements.map(item => tupleElement(item, seen)).join(', ')}]`
    if (ts.isUnionTypeNode(node)) {
      return node.types
        .map(item => operand(item, seen))
        .toSorted(textOrder)
        .join(' | ')
    }
    if (ts.isIntersectionTypeNode(node)) return node.types.map(item => operand(item, seen)).join(' & ')
    if (ts.isTypeOperatorNode(node)) return `${ts.tokenToString(node.operator) ?? ''} ${postfix(node.type, seen)}`
    if (ts.isIndexedAccessTypeNode(node)) return `${postfix(node.objectType, seen)}[${write(node.indexType, seen)}]`
    if (ts.isFunctionTypeNode(node)) return `${parameters(node.parameters, seen)} => ${write(node.type, seen)}`
    if (ts.isConstructorTypeNode(node)) return `new ${parameters(node.parameters, seen)} => ${write(node.type, seen)}`
    if (ts.isTypeLiteralNode(node)) return literal(node, seen)
    return resolved(node, seen)
  }
  /** An annotation's text from its syntax, or nothing for one that depends on a type parameter (the checker writes it). */
  const written = (declared: ts.TypeNode | undefined, seen: Trail): string | undefined => {
    if (!declared || generic(declared)) return undefined
    return write(declared, seen)
  }
  return {written}
}
