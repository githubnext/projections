import ts from 'typescript'
import {ignoredAt} from './directives.js'
import {implicitAny, implicitDeclaration, unresolvedType} from './implicit.js'
import type {UntypedModule} from './untyped.js'
import {importedModule} from './printing.js'

/** A type the public API uses that didn't resolve: its name as the source writes it, and where (a compiler file name). */
export interface Unresolved {
  name: string
  file: string
  line: number
  /**
   * Whether it is a name imported from a module that resolved to JavaScript without declarations, which TypeScript
   * types as `any` unless `noImplicitAny` says so (TS7016): an implicit `any`, rather than a type that didn't resolve.
   */
  implicit?: boolean
  /**
   * Whether every place the compiler reports why it didn't resolve is under a `@ts-ignore` or `@ts-expect-error`, as a
   * dependency's declarations import an optional peer it may not have installed: the compiler accepts it.
   */
  ignored?: boolean
}

export {unresolvedType}

/** Whether an identifier names what its parent declares or accesses, rather than referring to something by itself. */
function naming(identifier: ts.Identifier): boolean {
  const parent = identifier.parent
  return (
    ('name' in parent && parent.name === identifier) ||
    (ts.isPropertyAccessExpression(parent) && parent.name === identifier) ||
    (ts.isQualifiedName(parent) && parent.right === identifier)
  )
}

/**
 * A type node's name as written: `Missing`, `ns.Missing`, `import("pkg").Missing`, `typeof missing`. An absolute module
 * path in an import type is its file's name alone, as the type printer writes it, so no host path is reported.
 */
function written(node: ts.TypeNode, source: ts.SourceFile): string {
  if (ts.isTypeReferenceNode(node)) return node.typeName.getText(source)
  if (ts.isExpressionWithTypeArguments(node)) return node.expression.getText(source)
  if (ts.isImportTypeNode(node)) {
    const argument = ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal) ? node.argument.literal.text : ''
    return `${node.isTypeOf ? 'typeof ' : ''}import(${JSON.stringify(importedModule(argument))})${node.qualifier ? `.${node.qualifier.getText(source)}` : ''}`
  }
  return node.getText(source)
}

/**
 * Whether an identifier names something declared, through any import alias: a namespace that declares types alone
 * (`BaseJSX` in `BaseJSX.IntrinsicElements`) has no value, so its type is the checker's error type, yet it resolves.
 */
function resolves(checker: ts.TypeChecker, identifier: ts.Identifier): boolean {
  const symbol = checker.getSymbolAtLocation(identifier)
  if (!symbol) return false
  const target = symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol
  return (target.declarations?.length ?? 0) > 0
}

/** Whether a node is a class member the API leaves out: `private`, or named `#private`. */
function hidden(node: ts.Node): boolean {
  if (!ts.isClassElement(node)) return false
  const isPrivate = ts.canHaveModifiers(node) && (ts.getModifiers(node) ?? []).some(item => item.kind === ts.SyntaxKind.PrivateKeyword)
  return isPrivate || (node.name !== undefined && ts.isPrivateIdentifier(node.name))
}

/** The type references and names in `node` that don't resolve, outside function bodies and private members. */
function unresolvedNodes(checker: ts.TypeChecker, node: ts.Node): (ts.TypeNode | ts.Identifier)[] {
  const found: (ts.TypeNode | ts.Identifier)[] = []
  const visit = (child: ts.Node): void => {
    const reference =
      ts.isTypeReferenceNode(child) || ts.isExpressionWithTypeArguments(child) || ts.isImportTypeNode(child) || ts.isTypeQueryNode(child)
    if (ts.isBlock(child) || hidden(child)) {
      // A function body or a private member isn't the API.
    } else if (ts.isArrowFunction(child)) {
      // Nor is an arrow function's expression body.
      ts.forEachChild(child, part => (part === child.body ? undefined : visit(part)))
    } else if (reference && unresolvedType(checker.getTypeFromTypeNode(child))) {
      found.push(child)
    } else if (
      !reference &&
      ts.isIdentifier(child) &&
      !naming(child) &&
      !resolves(checker, child) &&
      unresolvedType(checker.getTypeAtLocation(child))
    ) {
      found.push(child)
    } else {
      ts.forEachChild(child, visit)
    }
  }
  visit(node)
  return found
}

/** Whether a symbol has a declaration: the compiler's unknown symbol, which an import that doesn't resolve gives, has none. */
function declared(symbol: ts.Symbol | undefined): symbol is ts.Symbol {
  return (symbol?.declarations?.length ?? 0) > 0
}

/** A symbol the checker found for a name, unless it is its unknown symbol, which a name that doesn't resolve gets. */
function known(symbol: ts.Symbol | undefined): ts.Symbol | undefined {
  if (symbol && (symbol.flags & ts.SymbolFlags.Alias || declared(symbol))) return symbol
  return undefined
}

/** What a symbol names once its aliases are followed, unless that is nothing: an import whose target doesn't resolve. */
function declaredTarget(checker: ts.TypeChecker, symbol: ts.Symbol | undefined): ts.Symbol | undefined {
  const resolved = symbol && symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol
  return declared(resolved) ? resolved : undefined
}

/** The import or export declaration an alias declaration is part of: its module specifier, if it is written as one. */
function specifierOf(declaration: ts.Node): ts.Expression | undefined {
  for (let node: ts.Node = declaration; !ts.isSourceFile(node); node = node.parent) {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return node.moduleSpecifier
    if (ts.isImportEqualsDeclaration(node)) {
      return ts.isExternalModuleReference(node.moduleReference) ? node.moduleReference.expression : undefined
    }
  }
  return undefined
}

/**
 * Where the compiler reports that an alias's import doesn't resolve: its module specifier when the module doesn't
 * (TS2307), else the name it imports (TS2305).
 */
function aliasCause(checker: ts.TypeChecker, declaration: ts.Declaration): ts.Node {
  const specifier = specifierOf(declaration)
  if (specifier && !checker.getSymbolAtLocation(specifier)) return specifier
  if (ts.isImportSpecifier(declaration) || ts.isExportSpecifier(declaration)) return declaration.propertyName ?? declaration.name
  return declaration
}

/** Where the compiler reports why each declaration followed didn't resolve; `undefined` while one is followed. */
type Followed = Map<ts.Node, ts.Node[] | undefined>

/** Where the compiler reports why a declaration's type didn't resolve: what it writes that doesn't, once each. */
function declarationCauses(checker: ts.TypeChecker, declaration: ts.Declaration, followed: Followed): ts.Node[] | undefined {
  // One that recurs while followed is unknown.
  if (followed.has(declaration)) return followed.get(declaration)
  followed.set(declaration, undefined)
  const causes: ts.Node[] = []
  for (const node of unresolvedNodes(checker, declaration)) {
    const found = causesOf(checker, node, followed)
    if (!found) return undefined
    causes.push(...found)
  }
  const result = causes.length ? causes : undefined
  followed.set(declaration, result)
  return result
}

/**
 * Where the compiler reports why a symbol's type didn't resolve: the alias in its chain whose target doesn't, else
 * what its declarations write that doesn't resolve.
 */
function symbolCauses(checker: ts.TypeChecker, symbol: ts.Symbol, followed: Followed): ts.Node[] | undefined {
  let current = symbol
  const chain = new Set<ts.Symbol>()
  while (current.flags & ts.SymbolFlags.Alias) {
    const [declaration] = current.declarations ?? []
    if (!declaration || chain.has(current)) return undefined
    chain.add(current)
    const next = checker.getImmediateAliasedSymbol(current)
    if (!declared(next)) return [aliasCause(checker, declaration)]
    current = next
  }
  const causes: ts.Node[] = []
  for (const declaration of current.declarations ?? []) {
    const found = declarationCauses(checker, declaration, followed)
    if (!found) return undefined
    causes.push(...found)
  }
  return causes.length ? causes : undefined
}

/** Where the compiler reports why a name (`Missing`, `ns.Missing`) didn't resolve. */
function nameCauses(checker: ts.TypeChecker, name: ts.Node, followed: Followed): ts.Node[] | undefined {
  if (ts.isQualifiedName(name) || ts.isPropertyAccessExpression(name)) {
    const [left, right] = ts.isQualifiedName(name) ? [name.left, name.right] : [name.expression, name.name]
    const symbol = known(checker.getSymbolAtLocation(right))
    if (symbol) return symbolCauses(checker, symbol, followed)
    // A namespace that doesn't resolve explains its members; one that does lacks the member.
    if (!declaredTarget(checker, checker.getSymbolAtLocation(left))) return nameCauses(checker, left, followed)
    return [right]
  }
  if (!ts.isIdentifier(name)) return undefined
  const symbol = known(checker.getSymbolAtLocation(name))
  if (!symbol) return [name]
  return symbolCauses(checker, symbol, followed)
}

/** Where the compiler reports why a type reference or name that didn't resolve doesn't, or `undefined` when unknown. */
function causesOf(checker: ts.TypeChecker, node: ts.Node, followed: Followed): ts.Node[] | undefined {
  if (ts.isTypeReferenceNode(node)) return nameCauses(checker, node.typeName, followed)
  if (ts.isExpressionWithTypeArguments(node)) return nameCauses(checker, node.expression, followed)
  if (ts.isTypeQueryNode(node)) return nameCauses(checker, node.exprName, followed)
  if (ts.isImportTypeNode(node)) {
    const argument = ts.isLiteralTypeNode(node.argument) ? node.argument.literal : node.argument
    if (!checker.getSymbolAtLocation(argument)) return [argument]
    if (node.qualifier) return nameCauses(checker, node.qualifier, followed)
    return undefined
  }
  return nameCauses(checker, node, followed)
}

/** Whether every place the compiler reports why `node` didn't resolve is under a directive to ignore it. */
function ignoredError(checker: ts.TypeChecker, node: ts.Node): boolean {
  const causes = causesOf(checker, node, new Map())
  return causes?.every(ignoredAt) === true
}

/**
 * The type references and names in `node` that don't resolve, outside function bodies, which aren't the API's. Where
 * none does (a type inferred from another module's), the declaration itself, so the failure still says where to look.
 * Without `noImplicitAny`, one imported from a module that resolved to JavaScript without declarations (`untyped`) is
 * marked `implicit`: TypeScript types it as `any`. One whose error the compiler is told to ignore is marked `ignored`.
 */
export function unresolvedIn(checker: ts.TypeChecker, node: ts.Node, untyped?: UntypedModule): Unresolved[] {
  const source = node.getSourceFile()
  return unresolvedNodes(checker, node).map(child => {
    const line = source.getLineAndCharacterOfPosition(child.getStart(source)).line + 1
    const name = ts.isIdentifier(child) ? child.text : written(child, source)
    if (untyped && implicitAny(checker, child, untyped)) return {name, file: source.fileName, line, implicit: true}
    if (ignoredError(checker, child)) return {name, file: source.fileName, line, ignored: true}
    return {name, file: source.fileName, line}
  })
}

/** A declaration's name, for a failure that can't name the type itself. */
export function declarationName(node: ts.Node): string {
  const name = ts.forEachChild(node, child => ('name' in node && node.name === child ? child : undefined))
  return name ? name.getText(node.getSourceFile()) : ts.SyntaxKind[node.kind]
}

/**
 * Whether the type of a declaration that writes no unresolved name is an implicit `any`: one inferred from a value
 * (`implicitDeclaration`), never one it annotates, whose error type then comes from elsewhere.
 */
export function implicitInference(checker: ts.TypeChecker, frame: ts.Node, untyped: UntypedModule): boolean {
  if (ts.isTypeNode(frame) || ts.isTypeAliasDeclaration(frame) || ts.isInterfaceDeclaration(frame) || ts.isTypeElement(frame)) return false
  const annotated =
    (ts.isFunctionLike(frame) || ts.isVariableDeclaration(frame) || ts.isPropertyDeclaration(frame) || ts.isParameter(frame)) &&
    frame.type !== undefined
  return !annotated && implicitDeclaration(checker, frame, untyped)
}
