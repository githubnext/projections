// What a class's, interface's or alias's bases reach that another file can add to: a global (`Error`), a dependency's
// declaration (`Request`), or a `declare module "…"`'s, which an ambient types package or a module that augments others
// may add members to (see `ambient.ts`).
import ts from 'typescript'
import {place, Walk} from './bases.js'
import {entityText, importTypeText, targetOf} from './syntax-nodes.js'
import type {Unresolved} from './unresolved.js'

/** Whether a JavaScript file is a CommonJS module, whose declarations are its own, not global. */
const commonJs = (file: ts.SourceFile): boolean =>
  (file as ts.SourceFile & {commonJsModuleIndicator?: unknown}).commonJsModuleIndicator !== undefined

/** Whether a module declaration decides its contents' scope: `declare global`, or `declare module "…"`. */
const scoping = (node: ts.ModuleDeclaration): boolean =>
  (node.flags & ts.NodeFlags.GlobalAugmentation) !== 0 || ts.isStringLiteral(node.name)

/** A dependency's files are under a `node_modules` directory, as the compiler names them. */
export const DEPENDENCY_DIRECTORY = '/node_modules/'

/**
 * Whether another file can add to a declaration: one in the global scope (`interface ErrorConstructor` in a script, or
 * in `declare global`), which any file the program loads can add to, or one in a dependency's module or a `declare
 * module "…"`, which a module augmentation (`declare module "express" { … }`) can. The package's own modules can only
 * be added to by its own sources, which are read, unless some of them aren't there (`own`): then any declaration can
 * be.
 */
export function openScope(declaration: ts.Node, own = false): boolean {
  if (own) return true
  // A module's own symbol (`import * as ns`) is declared by its file, which a module augmentation can add to.
  const scope = ts.isSourceFile(declaration)
    ? declaration
    : ts.findAncestor(declaration.parent, node => ts.isSourceFile(node) || (ts.isModuleDeclaration(node) && scoping(node)))
  if (scope === undefined) return false
  else if (ts.isModuleDeclaration(scope)) return true
  else if (ts.isSourceFile(scope)) return (!ts.isExternalModule(scope) && !commonJs(scope)) || scope.fileName.includes(DEPENDENCY_DIRECTORY)
  else return false
}

/**
 * What another file can add members to: an interface, class, enum or namespace, which declarations merge into, or a
 * variable, whose type may be one (`var Error: ErrorConstructor`). A type alias or function can't be added to, so a
 * global one (`Readonly`, `Record`) is looked through, as any other alias is.
 */
export const augmentable = (symbol: ts.Symbol): boolean =>
  (symbol.flags &
    (ts.SymbolFlags.Interface | ts.SymbolFlags.Class | ts.SymbolFlags.Enum | ts.SymbolFlags.Module | ts.SymbolFlags.Variable)) !==
  0

/** The name a heritage clause gives a base it computes (`extends mixin(Base)`), whose declarations aren't named. */
export const COMPUTED_BASE = '<expression>'

/** Whether an expression names a declaration (`Base`, `api.Base`), rather than computing one. */
const entityName = (node: ts.Node): boolean => ts.isIdentifier(node) || (ts.isPropertyAccessExpression(node) && entityName(node.expression))

/**
 * What each declared type's bases reach that another file can add to (see `openScope`), where they name it. A base
 * computed by an expression (`extends mixin(Base)`) is counted too, as what it reaches isn't named.
 */
class OpenReach extends Walk {
  readonly #own: boolean

  constructor(checker: ts.TypeChecker, own: boolean) {
    super(checker)
    this.#own = own
  }

  /** Whether another file can add to `symbol` (see `openScope`): members, or a function's overloads. */
  open(symbol: ts.Symbol): boolean {
    const addable = augmentable(symbol) || (symbol.flags & ts.SymbolFlags.Function) !== 0
    return addable && (symbol.declarations ?? []).some(declaration => openScope(declaration, this.#own))
  }

  /** An import type's declaration, if another file can add to it, else what it reaches. */
  protected imported(node: ts.ImportTypeNode): readonly Unresolved[] {
    const type = this.checker.getTypeFromTypeNode(node)
    const symbol = type.aliasSymbol ?? type.getSymbol()
    if (symbol === undefined) return []
    else if (this.open(symbol)) return [place(node, importTypeText(node, ''))]
    else return this.of(symbol)
  }

  /** A reference's name, if it can be added to (its declarations need go no further), else what the type it names reaches. */
  protected at(node: ts.TypeReferenceNode | ts.ExpressionWithTypeArguments, name: ts.Node): readonly Unresolved[] {
    const resolved = targetOf(this.checker, name)
    if (resolved === undefined) return ts.isExpressionWithTypeArguments(node) && !entityName(name) ? [place(node, COMPUTED_BASE)] : []
    else if (resolved.flags & ts.SymbolFlags.TypeParameter) return []
    else if (this.open(resolved)) return [place(node, entityText(name))]
    else return this.of(resolved)
  }
}

/** Each checker's reaches, one for each of `own`'s values, kept while the checker is. */
const openReaches = new WeakMap<ts.TypeChecker, Map<boolean, OpenReach>>()

/**
 * Where `symbol`'s bases (its `extends`, or an alias's right side), through every type they name in turn, name a type
 * another file can add members to (with `own`, the package's own too) (`Error`, `PromiseLike`, a dependency's `Request`), as written: an ambient types
 * package or module that isn't there may have added to it. Each declared type is looked at once per checker.
 */
export function openBases(checker: ts.TypeChecker, symbol: ts.Symbol, own = false): readonly Unresolved[] {
  const reaches = openReaches.get(checker) ?? new Map<boolean, OpenReach>()
  openReaches.set(checker, reaches)
  const reach = reaches.get(own) ?? new OpenReach(checker, own)
  reaches.set(own, reach)
  return reach.of(symbol)
}

/** Whether another file can add to `symbol` itself (see `openScope`; `own` as `openBases` takes it). */
export function openSymbol(checker: ts.TypeChecker, symbol: ts.Symbol, own = false): boolean {
  const reaches = openReaches.get(checker) ?? new Map<boolean, OpenReach>()
  openReaches.set(checker, reaches)
  const reach = reaches.get(own) ?? new OpenReach(checker, own)
  reaches.set(own, reach)
  return reach.open(symbol)
}
