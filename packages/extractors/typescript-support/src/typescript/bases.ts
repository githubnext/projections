// Syntax first: the types a class's or interface's bases reach that didn't resolve, however far away. A base that
// resolves (`Partial<Omit<TextInputProps, 'onChange'>>`) can still be built from one that didn't (`TextInputProps`
// extending a type from a dependency that isn't installed), and then the members it would give are missing with
// nothing to say so. The declaration is marked with those types instead. Likewise the global types they reach
// (`Error`), to which an ambient types package that isn't installed would have added members (see `ambient.ts`).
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

/** What each declared type's bases reach, for one checker, each type looked at once: what `at` finds where a name is. */
abstract class Walk {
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
    const reference = referenced(node)
    const here = reference ? this.at(reference.node, reference.name) : []
    const below: Unresolved[] = []
    ts.forEachChild(node, child => {
      if (child !== reference?.name) below.push(...this.within(child))
    })
    return [...here, ...below]
  }

  /** What a reference reaches. */
  protected abstract at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[]
}

/** What each declared type's bases reach that didn't resolve. */
class Reach extends Walk {
  /** A reference's name, if it didn't resolve, else what the type it names reaches. */
  protected at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[] {
    const checker = this.checker
    const resolved = targetOf(checker, name)
    if (resolved === undefined) {
      const type = ts.isExpressionWithTypeArguments(node) ? checker.getTypeAtLocation(node) : checker.getTypeFromTypeNode(node)
      return unresolvedType(type) ? [place(node, entityText(name))] : []
    } else if (resolved.flags & ts.SymbolFlags.TypeParameter) return []
    else return this.of(resolved)
  }
}

/** Whether a JavaScript file is a CommonJS module, whose declarations are its own, not global. */
const commonJs = (file: ts.SourceFile): boolean =>
  (file as ts.SourceFile & {commonJsModuleIndicator?: unknown}).commonJsModuleIndicator !== undefined

/** Whether a module declaration decides its contents' scope: `declare global`, or `declare module "…"`. */
const scoping = (node: ts.ModuleDeclaration): boolean =>
  (node.flags & ts.NodeFlags.GlobalAugmentation) !== 0 || ts.isStringLiteral(node.name)

/**
 * Whether a declaration is in the global scope, where any file the program loads can add to it (`interface
 * ErrorConstructor` in a script, or in `declare global`), rather than in a module or `declare module "…"`.
 */
function globalScope(declaration: ts.Node): boolean {
  const scope = ts.findAncestor(declaration.parent, node => ts.isSourceFile(node) || (ts.isModuleDeclaration(node) && scoping(node)))
  if (scope === undefined) return false
  else if (ts.isSourceFile(scope)) return !ts.isExternalModule(scope) && !commonJs(scope)
  else return ts.isModuleDeclaration(scope) && !ts.isStringLiteral(scope.name)
}

/**
 * What another file can add members to: an interface, class, enum or namespace, which declarations merge into, or a
 * variable, whose type may be one (`var Error: ErrorConstructor`). A type alias or function can't be added to, so a
 * global one (`Readonly`, `Record`) is looked through, as any other alias is.
 */
const augmentable = (symbol: ts.Symbol): boolean =>
  (symbol.flags &
    (ts.SymbolFlags.Interface | ts.SymbolFlags.Class | ts.SymbolFlags.Enum | ts.SymbolFlags.Module | ts.SymbolFlags.Variable)) !==
  0

/** What each declared type's bases reach that is global and can be added to, where they name it. */
class GlobalReach extends Walk {
  /** A reference's name, if it is global (its declarations need go no further), else what the type it names reaches. */
  protected at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[] {
    const resolved = targetOf(this.checker, name)
    if (resolved === undefined || resolved.flags & ts.SymbolFlags.TypeParameter) return []
    else if (augmentable(resolved) && (resolved.declarations ?? []).some(globalScope)) return [place(node, entityText(name))]
    else return this.of(resolved)
  }
}

/** Each checker's reaches, kept while the checker is. */
const reaches = new WeakMap<ts.TypeChecker, Reach>()
const globalReaches = new WeakMap<ts.TypeChecker, GlobalReach>()

/**
 * The types that didn't resolve that `symbol`'s bases reach (its `extends`, or an alias's right side), through every type
 * they name in turn, as written where they are written. Each declared type is looked at once per checker.
 */
export function unresolvedBases(checker: ts.TypeChecker, symbol: ts.Symbol): readonly Unresolved[] {
  const reach = reaches.get(checker) ?? new Reach(checker)
  reaches.set(checker, reach)
  return reach.of(symbol)
}

/**
 * Where `symbol`'s bases (its `extends`, or an alias's right side), through every type they name in turn, name a global
 * type (`Error`, `PromiseLike`), as written: any file the program loads can add members to one, an ambient types
 * package that isn't installed included. Each declared type is looked at once per checker.
 */
export function globalBases(checker: ts.TypeChecker, symbol: ts.Symbol): readonly Unresolved[] {
  const reach = globalReaches.get(checker) ?? new GlobalReach(checker)
  globalReaches.set(checker, reach)
  return reach.of(symbol)
}
