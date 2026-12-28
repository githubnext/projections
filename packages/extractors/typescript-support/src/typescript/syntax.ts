// Syntax first: the text of a type annotation from the syntax the declaration writes, the checker resolving only the
// names in it (docs/design/typescript-public-api-syntax-first.md). A name that doesn't resolve is written as written
// and recorded, never failing the extraction.
import ts from 'typescript'
import {textOrder} from './printing.js'
import {unresolvedType} from './errors.js'
import type {Trail} from './text.js'
import {unwrap} from './written.js'
import {
  aliasOf,
  computedFromValue,
  entityText,
  importTypeText,
  keyedByValue,
  keywordText,
  literalText,
  loose,
  groupedBeforePostfix,
  NAMED,
  survivingMembers,
  targetOf,
  type Write,
} from './syntax-nodes.js'
import {abstractConstructor, predicateText, signatureHead, tupleElement, typeLiteral} from './syntax-signatures.js'
import {Shadows} from './shadows.js'
import {perNode} from './per-node.js'
import {Qualifier} from './qualify.js'
import {Computed} from './computed.js'

/** What writing an annotation from its syntax needs of the type renderer (syntax first). */
export interface SyntaxRenderer {
  /** A type's text as the checker gives it: what syntax can't say, a type parameter's or a declaration this package hides. */
  type: (value: ts.Type, seen: Trail, expand?: ts.Symbol) => string
  /** Whether a symbol is always spelled by its name: exported, a declaration file's, or another package's. */
  spelled: (symbol: ts.Symbol) => boolean
  /** The name a symbol `spelled` is spelled by: its own, or by its namespace's (`API.Left`). */
  nameOf: (symbol: ts.Symbol) => string
  /** A type's text as a union or intersection operand: a function or conditional type the checker wrote, grouped. */
  operand: (text: string) => string
  /** Record a name an annotation writes that didn't resolve, where it is written. */
  unresolved: (node: ts.Node, name: string) => void
  /**
   * How many times rendering has recorded a type that didn't resolve, however (a name as written, or the checker's
   * text), so a reference can tell whether its arguments met one.
   */
  recorded: () => number
  /** The name an entry point exports a symbol by, if one does. */
  exportedName: (symbol: ts.Symbol) => string | undefined
  /** A file's text as the compiler read it (a dependency's manifest), or nothing for one it didn't. */
  read: (fileName: string) => string | undefined
}

/**
 * Syntax first: an annotation's text from the syntax the declaration writes, each name in it resolved by the checker.
 * A name that resolves to a type spelled by name is written by that name (so an import alias reads as what it
 * imports); any other (a type parameter, an enum member, a declaration this package hides) is the checker's text, as
 * `type` writes it. A name that doesn't resolve is written as the declaration writes it and recorded (`unresolved`),
 * never failing. Union members are written in text order and arrays as `Array<T>`, as the checker's are. The checker
 * writes what syntax can't say: an annotation that depends on a type parameter (so an inherited member of an
 * instantiated generic keeps its arguments), a type computed from a value's (`Static<typeof schema>`), a type literal
 * keyed by a value, and a kind of type this printer has no rule for (a conditional, mapped or template literal type).
 */
export function syntaxWrittenOf(checker: ts.TypeChecker, render: SyntaxRenderer) {
  // Each node's type and whether it writes a type parameter, read once: an annotation is written again wherever the
  // declaration that writes it is rendered, an unexported type's members from every expansion of it.
  // A heritage clause's base is an expression (`extends mixin(Base)`), whose type is the checker's at its location.
  const typeOf = perNode((node: ts.TypeNode): ts.Type =>
    ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node),
  )
  const generic: (node: ts.Node) => boolean = perNode(
    (node: ts.Node): boolean =>
      (ts.isTypeNode(node) && (ts.isThisTypeNode(node) || Boolean(typeOf(node).flags & ts.TypeFlags.Instantiable))) ||
      (ts.forEachChild(node, child => generic(child) || undefined) ?? false),
  )
  /**
   * `value`'s text as the checker gives it for `node`. A type alias's own right-hand side is written out, never by the
   * alias's name, which the checker gives the instantiation of a generic alias it names (`type Option = Thenable<…>`).
   */
  const checkerText = (node: ts.TypeNode, value: ts.Type, seen: Trail): string => {
    const alias = aliasOf(node)
    return render.type(value, seen, alias && checker.getSymbolAtLocation(alias.name))
  }
  const mark = (node: ts.Node, text: string): void => {
    render.unresolved(node, text)
  }
  const computed = new Computed(checker)
  /** The checker's text for a node, with what it was computed from that didn't resolve met (see `Computed`). */
  const resolved = (node: ts.TypeNode, seen: Trail): string => {
    computed.meetWithin(node, mark)
    return checkerText(node, typeOf(node), seen)
  }
  const typeArguments = (nodes: readonly ts.TypeNode[] | undefined, seen: Trail): string =>
    nodes !== undefined && nodes.length > 0 ? `<${nodes.map(item => write(item, seen)).join(', ')}>` : ''
  const shadows = new Shadows(checker)
  const qualifier = new Qualifier(checker, (node, name) => shadows.means(node, name), render.exportedName, render.read)
  /**
   * The name a symbol is spelled by here: its canonical name, unless that names something else where it's written (an
   * import renamed `AppShape` beside a type parameter `Shape`), when it's a name that means it wherever the API is read
   * (see `Qualifier`): the name as written is often one only its file knows (an import's local name).
   */
  const spelledHere = (node: ts.Node, name: ts.EntityName | ts.Expression, symbol: ts.Symbol): string => {
    const canonical = render.nameOf(symbol)
    const [first = canonical] = canonical.split('.')
    if (entityText(name) !== canonical && shadows.shadowed(node, first, symbol)) return qualifier.name(node, symbol, name)
    else return canonical
  }

  /**
   * A name written by reference (`Options`, `api.Options<T>`, `extends Base`), as the rule above writes it. Where the
   * type doesn't resolve, the name is recorded if it's the name that didn't (`Hono`), else what its arguments name
   * (`Partial<Hono>` records `Hono`), else, when they name nothing that didn't, the reference as a whole.
   */
  const reference = (
    node: ts.TypeNode,
    name: ts.EntityName | ts.Expression,
    args: readonly ts.TypeNode[] | undefined,
    seen: Trail,
  ): string => {
    const value = typeOf(node)
    const symbol = targetOf(checker, name)
    if (unresolvedType(value)) {
      const before = render.recorded()
      const text = `${symbol ? spelledHere(node, name, symbol) : entityText(name)}${typeArguments(args, seen)}`
      if (!symbol || render.recorded() === before) mark(node, entityText(name))
      return text
    }
    // An alias's value is computed from its right side: what that names that didn't resolve is met here too.
    computed.meetAlias(symbol, mark)
    if (symbol === undefined || !render.spelled(symbol)) return checkerText(node, value, seen)
    else return `${spelledHere(node, name, symbol)}${typeArguments(args, seen)}`
  }
  /** A `typeof` or import type: the checker's text, or as written where it doesn't resolve. */
  const query = (node: ts.ImportTypeNode | ts.TypeQueryNode, seen: Trail): string => {
    if (!unresolvedType(typeOf(node))) return resolved(node, seen)
    const args = typeArguments(node.typeArguments, seen)
    const text = ts.isImportTypeNode(node) ? importTypeText(node, args) : `typeof ${entityText(node.exprName)}${args}`
    mark(node, text)
    return text
  }
  /** Whether the checker's text for a type is a union or intersection to group: not one spelled by a name. */
  const compound = (node: ts.TypeNode, text: string): boolean => {
    const value = typeOf(node)
    return (value.isUnion() || value.isIntersection()) && !NAMED.test(text)
  }
  /** A union's or intersection's operand, grouped where it binds looser: an intersection's unions too. */
  const operand = (node: ts.TypeNode, seen: Trail, intersecting: boolean): string => {
    const inner = unwrap(node)
    const text = write(inner, seen)
    const union = intersecting && (ts.isUnionTypeNode(inner) || (!ts.isIntersectionTypeNode(inner) && compound(inner, text)))
    if (loose(inner) || union) return `(${text})`
    else return render.operand(text)
  }
  /** A type written before a postfix `[]` or `[K]`, grouped where it binds looser, checker text included. */
  const postfix = (node: ts.TypeNode, seen: Trail): string => {
    const inner = unwrap(node)
    const text = write(inner, seen)
    const grouped = groupedBeforePostfix(inner) ?? (compound(inner, text) || render.operand(text) !== text)
    return grouped ? `(${text})` : text
  }
  /** An array, as the checker writes one: `Array<T>`, `ReadonlyArray<T>`, whichever way the source spells it. */
  const array = (node: ts.TypeNode, seen: Trail): string | undefined => {
    const inner = ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.ReadonlyKeyword ? unwrap(node.type) : undefined
    if (ts.isArrayTypeNode(node)) return `Array<${write(node.elementType, seen)}>`
    else if (inner && ts.isArrayTypeNode(inner)) return `ReadonlyArray<${write(inner.elementType, seen)}>`
    else return undefined
  }
  /** Each kind of type node this printer writes from its syntax; any other is the checker's (`resolved`). */
  const syntactic = (node: ts.TypeNode, seen: Trail): string | undefined => {
    const next: Write = item => write(item, seen)
    const postfixed: Write = item => postfix(item, seen)
    if (ts.isLiteralTypeNode(node)) return literalText(node)
    if (ts.isTypeReferenceNode(node)) return reference(node, node.typeName, node.typeArguments, seen)
    if (ts.isExpressionWithTypeArguments(node)) return reference(node, node.expression, node.typeArguments, seen)
    if (ts.isImportTypeNode(node) || ts.isTypeQueryNode(node)) return query(node, seen)
    if (ts.isTupleTypeNode(node)) return `[${node.elements.map(item => tupleElement(item, next, postfixed)).join(', ')}]`
    if (ts.isUnionTypeNode(node)) {
      return survivingMembers(node, typeOf)
        .map(item => operand(item, seen, false))
        .toSorted(textOrder)
        .join(' | ')
    }
    if (ts.isIntersectionTypeNode(node)) return node.types.map(item => operand(item, seen, true)).join(' & ')
    if (ts.isTypeOperatorNode(node)) return `${ts.tokenToString(node.operator) ?? ''} ${postfix(node.type, seen)}`
    if (ts.isIndexedAccessTypeNode(node)) return `${postfix(node.objectType, seen)}[${write(node.indexType, seen)}]`
    if (ts.isFunctionTypeNode(node)) return `${signatureHead(node, next)} => ${write(node.type, seen)}`
    if (ts.isConstructorTypeNode(node)) {
      return `${abstractConstructor(node) ? 'abstract ' : ''}new ${signatureHead(node, next)} => ${write(node.type, seen)}`
    }
    if (ts.isTypePredicateNode(node)) return predicateText(node, next)
    if (ts.isTypeLiteralNode(node)) return typeLiteral(node, next)
    return undefined
  }
  function write(written: ts.TypeNode, seen: Trail): string {
    const node = unwrap(written)
    if (computedFromValue(node) || keyedByValue(node)) return resolved(node, seen)
    return keywordText(node) ?? array(node, seen) ?? syntactic(node, seen) ?? resolved(node, seen)
  }
  /** An annotation's text from its syntax, or nothing for one that depends on a type parameter (the checker writes it). */
  const written = (declared: ts.TypeNode | undefined, seen: Trail): string | undefined => {
    if (!declared || generic(declared)) return undefined
    return write(declared, seen)
  }
  return {written}
}
