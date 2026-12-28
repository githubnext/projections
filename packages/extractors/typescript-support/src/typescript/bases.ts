// Syntax first: the types a class's or interface's bases reach that didn't resolve, however far away. A base that
// resolves (`Partial<Omit<TextInputProps, 'onChange'>>`) can still be built from one that didn't (`TextInputProps`
// extending a type from a dependency that isn't installed), and then the members it would give are missing with
// nothing to say so. The declaration is marked with those types instead. Likewise the types they reach that another
// file can add to (`Error`, a dependency's `Request`), to which an ambient types package or module that isn't there
// would have added members (see `ambient.ts`).
import ts from 'typescript'
import {unresolvedType} from './errors.js'
import {unresolvedKeys} from './unresolved-keys.js'
import {entityText, importTypeText, targetOf} from './syntax-nodes.js'
import type {Unresolved} from './unresolved.js'

/** Where a node is written, as an unresolved type is recorded. */
export function place(node: ts.Node, name: string): Unresolved {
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

/** What each declared type's bases reach, for one checker, each type looked at once: what `at` finds where a name is. */
export abstract class Walk {
  protected readonly checker: ts.TypeChecker
  readonly #known = new Map<ts.Symbol, readonly Unresolved[]>()

  constructor(checker: ts.TypeChecker) {
    this.checker = checker
  }

  /** What `declared`'s bases reach. */
  of(declared: ts.Symbol): readonly Unresolved[] {
    const found = this.#known.get(declared)
    if (found) return found
    // A type that reaches itself adds nothing while it's being looked at.
    this.#known.set(declared, [])
    const names = (declared.declarations ?? []).flatMap(shapeNodes).flatMap(node => this.within(node))
    this.#known.set(declared, names)
    return names
  }

  /** What a type node and the types it names reach. */
  within(node: ts.Node): Unresolved[] {
    if (ownShape(node)) return []
    // A mapped type's keys come from its constraint (and `as` clause): one that didn't resolve leaves its members
    // missing. Its value type is each member's own, marked where it's written.
    if (ts.isMappedTypeNode(node)) return [node.typeParameter.constraint, node.nameType].flatMap(part => (part ? this.within(part) : []))
    // An import type (`import("dep").Base`) names a module's declaration: whether it resolved is its type's.
    if (ts.isImportTypeNode(node)) return [...this.imported(node)]
    const reference = referenced(node)
    const here = reference ? this.at(reference.node, reference.name) : []
    const below: Unresolved[] = []
    ts.forEachChild(node, child => {
      if (child !== reference?.name) below.push(...this.within(child))
    })
    return [...here, ...below]
  }

  /** What an import type reaches. */
  protected abstract imported(node: ts.ImportTypeNode): readonly Unresolved[]

  /** What a reference reaches. */
  protected abstract at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[]
}

/** What each declared type's bases reach that didn't resolve. */
class Reach extends Walk {
  /** An import type, if it didn't resolve, else what the declaration it names reaches. */
  protected imported(node: ts.ImportTypeNode): readonly Unresolved[] {
    const type = this.checker.getTypeFromTypeNode(node)
    const symbol = type.aliasSymbol ?? type.getSymbol()
    if (unresolvedType(type)) return [place(node, importTypeText(node, ''))]
    else if (symbol) return this.of(symbol)
    else return []
  }

  /** A reference's name, if it didn't resolve, else what the type it names reaches. */
  protected at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[] {
    const checker = this.checker
    const resolved = targetOf(checker, name)
    if (resolved === undefined) {
      const type = ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node)
      return unresolvedType(type) ? [place(node, entityText(name))] : []
    } else if (resolved.flags & ts.SymbolFlags.TypeParameter) return []
    // A base's own members keyed by a value that didn't resolve leave its shape unknown too.
    const deeper = [...this.of(resolved), ...unresolvedKeys(checker, resolved).map(item => place(item.name, item.key))]
    // A name that resolves to what didn't, where nothing it names says what (`const Parent = Base`, a default that names
    // a type that didn't resolve), gives the checker's error type: the base is what didn't resolve.
    const type = ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node)
    if (deeper.length === 0 && unresolvedType(type)) return [place(node, entityText(name))]
    else return deeper
  }
}

/** Each checker's reaches, kept while the checker is. */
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
