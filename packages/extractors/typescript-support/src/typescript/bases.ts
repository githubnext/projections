// Syntax first: the types a class's or interface's bases reach that didn't resolve, however far away. A base that
// resolves (`Partial<Omit<TextInputProps, 'onChange'>>`) can still be built from one that didn't (`TextInputProps`
// extending a type from a dependency that isn't installed), and then the members it would give are missing with
// nothing to say so. The declaration is marked with those types instead.
import ts from 'typescript'
import {unresolvedType} from './errors.js'
import {entityText, targetOf} from './syntax-nodes.js'
import type {Unresolved} from './unresolved.js'

/** Where a node is written, as an unresolved type is recorded. */
function place(node: ts.Node, name: string): Unresolved {
  const source = node.getSourceFile()
  return {name, file: source.fileName, line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1}
}

/** The name a type reference or heritage type names (`Options`, `api.Options`, `mixin(Base)`), or nothing. */
function referenced(node: ts.Node): {node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments; name: ts.Node} | undefined {
  if (ts.isTypeReferenceNode(node)) return {node, name: node.typeName}
  else if (ts.isExpressionWithTypeArguments(node)) return {node, name: node.expression}
  else return undefined
}

/** Type nodes that don't give a base its members: a type literal's or function type's own members, which have theirs. */
const ownShape = (node: ts.Node): boolean => ts.isTypeLiteralNode(node) || ts.isFunctionTypeNode(node) || ts.isConstructorTypeNode(node)

/** The type nodes a declaration's members come from: a class's or interface's `extends`, a type alias's right side. */
function shapeNodes(declaration: ts.Declaration): readonly ts.Node[] {
  if (ts.isTypeAliasDeclaration(declaration)) return [declaration.type]
  if (!ts.isInterfaceDeclaration(declaration) && !ts.isClassLike(declaration)) return []
  return (declaration.heritageClauses ?? []).filter(clause => clause.token === ts.SyntaxKind.ExtendsKeyword).flatMap(clause => clause.types)
}

/** What each declared type's bases reach that didn't resolve, for one checker, each type looked at once. */
class Reach {
  readonly #checker: ts.TypeChecker
  readonly #known = new Map<ts.Symbol, readonly Unresolved[]>()

  constructor(checker: ts.TypeChecker) {
    this.#checker = checker
  }

  /** What `declared`'s bases reach that didn't resolve. */
  of(declared: ts.Symbol): readonly Unresolved[] {
    const found = this.#known.get(declared)
    if (found) return found
    // A type that reaches itself adds nothing while it's being looked at.
    this.#known.set(declared, [])
    const names = (declared.declarations ?? []).flatMap(shapeNodes).flatMap(node => this.within(node))
    this.#known.set(declared, names)
    return names
  }

  /** What a type node and the types it names reach that didn't resolve. */
  within(node: ts.Node): Unresolved[] {
    if (ownShape(node)) return []
    // A mapped type's keys come from its constraint (and `as` clause): one that didn't resolve leaves its members
    // missing. Its value type is each member's own, marked where it's written.
    if (ts.isMappedTypeNode(node)) return [node.typeParameter.constraint, node.nameType].flatMap(part => (part ? this.within(part) : []))
    const reference = referenced(node)
    const here = reference ? this.at(reference.node, reference.name) : []
    const below: Unresolved[] = []
    ts.forEachChild(node, child => {
      if (child !== reference?.name) below.push(...this.within(child))
    })
    return [...here, ...below]
  }

  /** A reference's name, if it didn't resolve, else what the type it names reaches. */
  at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[] {
    const checker = this.#checker
    const resolved = targetOf(checker, name)
    if (resolved === undefined) {
      const type = ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node)
      return unresolvedType(type) ? [place(node, entityText(name))] : []
    } else if (resolved.flags & ts.SymbolFlags.TypeParameter) return []
    else return this.of(resolved)
  }
}

/** Each checker's reach, kept while the checker is. */
const reaches = new WeakMap<ts.TypeChecker, Reach>()

/**
 * The types that didn't resolve that `symbol`'s bases reach (its `extends`, or an alias's right side), through every type
 * they name in turn, as written where they are written. Each declared type is looked at once per checker.
 */
export function unresolvedBases(checker: ts.TypeChecker, symbol: ts.Symbol): readonly Unresolved[] {
  const reach = reaches.get(checker) ?? new Reach(checker)
  reaches.set(checker, reach)
  return reach.of(symbol)
}
