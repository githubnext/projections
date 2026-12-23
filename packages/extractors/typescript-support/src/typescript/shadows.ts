// Syntax first: whether a name means something else where an annotation writes it (a type parameter `RouteId` beside
// an import renamed from `RouteId`), and the name to write instead, one that means the declaration wherever it's read.
//
// A name is looked up as the compiler scopes it, innermost first: the type parameters of the declarations around it
// and the types declared in the blocks and namespaces around it, then its file's names and the globals. The file's,
// which is most of them (the globals, lib's included), are listed once per file; the ones around it are read from the
// syntax, so a lookup costs a walk up the tree rather than a copy of every name in scope.
import ts from 'typescript'
import {importedModule} from './printing.js'

/** A declared module's quoted name, then the path to a declaration in it, as `getFullyQualifiedName` writes them. */
const MODULE_QUALIFIED = /^"(?<module>[^"]+)"\.(?<path>.+)$/u

/** The infer declarations of a conditional type's check, which its true branch can name. */
function inferred(node: ts.Node, into: ts.TypeParameterDeclaration[]): void {
  if (ts.isInferTypeNode(node)) into.push(node.typeParameter)
  ts.forEachChild(node, child => inferred(child, into))
}

/** The type declarations a block's statements make (`interface`, `type`, `class`, `enum`, `namespace`). */
function blockDeclarations(statements: readonly ts.Statement[]): ts.DeclarationStatement[] {
  return statements.filter(
    statement =>
      ts.isInterfaceDeclaration(statement) ||
      ts.isTypeAliasDeclaration(statement) ||
      ts.isClassDeclaration(statement) ||
      ts.isEnumDeclaration(statement) ||
      ts.isModuleDeclaration(statement),
  )
}

/** The type parameters a conditional type's true branch can name: those its check infers. */
function inferredIn(node: ts.ConditionalTypeNode): ts.TypeParameterDeclaration[] {
  const into: ts.TypeParameterDeclaration[] = []
  inferred(node.extendsType, into)
  return into
}

/** Whether a node declares type parameters its descendants can name. */
function parameterized(node: ts.Node): node is ts.DeclarationWithTypeParameters {
  return ts.isFunctionLike(node) || ts.isClassLike(node) || ts.isInterfaceDeclaration(node) || ts.isTypeAliasDeclaration(node)
}

export class Shadows {
  readonly #checker: ts.TypeChecker
  /** The type names each declaration, block or namespace around an annotation makes, by name. */
  readonly #own = new WeakMap<ts.Node, ReadonlyMap<string, ts.Symbol>>()
  /** Each file's type names, the globals' included, by name. */
  readonly #files = new WeakMap<ts.SourceFile, ReadonlyMap<string, ts.Symbol>>()

  constructor(checker: ts.TypeChecker) {
    this.#checker = checker
  }

  /** Whether `name` names something other than `symbol` where `node` is. */
  shadowed(node: ts.Node, name: string, symbol: ts.Symbol): boolean {
    const found = this.#lookup(node, name)
    return found !== undefined && this.#resolved(found) !== symbol
  }

  /**
   * A name for `symbol` (`written` here) that means it wherever it's read: its module's, as an
   * import type names it (`import("pkg").Options`), or the global's (`globalThis.WebSocket`). The module is the one
   * the written name imports when that's a package's, which readers can import too, else the declaring file's, by its
   * module alone (`importedModule`).
   */
  qualified(symbol: ts.Symbol, written: ts.EntityName | ts.Expression): string {
    const imported = this.#importedFrom(written)
    if (imported !== undefined) return imported
    const name = this.#checker.getFullyQualifiedName(symbol)
    const full = MODULE_QUALIFIED.exec(name)?.groups
    if (full?.module === undefined || full.path === undefined) return `globalThis.${name}`
    return `import(${JSON.stringify(importedModule(full.module))}).${full.path}`
  }

  /** The symbol `name` means where `node` is, if any: the innermost declaration of it around `node`. */
  #lookup(node: ts.Node, name: string): ts.Symbol | undefined {
    let child: ts.Node = node
    for (let at = node.parent; !ts.isSourceFile(at); child = at, at = at.parent) {
      if (ts.isConditionalTypeNode(at) && child === at.trueType) {
        const declared = inferredIn(at).find(parameter => parameter.name.text === name)
        if (declared) return this.#checker.getSymbolAtLocation(declared.name)
      }
      const found = this.#ownOf(at).get(name)
      if (found) return found
    }
    return this.#file(node.getSourceFile()).get(name)
  }

  /** The type names `at` makes for what's inside it. */
  #ownOf(at: ts.Node): ReadonlyMap<string, ts.Symbol> {
    const known = this.#own.get(at)
    if (known) return known
    const own = new Map<string, ts.Symbol>()
    const add = (name: ts.Node | undefined): void => {
      if (!name || !(ts.isIdentifier(name) || ts.isStringLiteral(name)) || own.has(name.text)) return
      const symbol = this.#checker.getSymbolAtLocation(name)
      if (symbol) own.set(name.text, symbol)
    }
    if (parameterized(at)) for (const parameter of ts.getEffectiveTypeParameterDeclarations(at)) add(parameter.name)
    if (ts.isMappedTypeNode(at)) add(at.typeParameter.name)
    if (ts.isBlock(at) || ts.isModuleBlock(at)) for (const statement of blockDeclarations(at.statements)) add(statement.name)
    if (ts.isModuleDeclaration(at)) {
      const namespace = this.#checker.getSymbolAtLocation(at.name)
      for (const item of namespace ? this.#checker.getExportsOfModule(namespace) : []) {
        // What a type name can mean: a type or a namespace, as `getSymbolsInScope` lists them below.
        if (item.flags & (ts.SymbolFlags.Type | ts.SymbolFlags.Namespace) && !own.has(item.name)) own.set(item.name, item)
      }
    }
    this.#own.set(at, own)
    return own
  }

  /** A file's type names, the globals' included, as the compiler lists them at the file's top level. */
  #file(file: ts.SourceFile): ReadonlyMap<string, ts.Symbol> {
    const known = this.#files.get(file)
    if (known) return known
    const names = new Map<string, ts.Symbol>()
    for (const item of this.#checker.getSymbolsInScope(file, ts.SymbolFlags.Type | ts.SymbolFlags.Namespace)) {
      if (!names.has(item.name)) names.set(item.name, item)
    }
    this.#files.set(file, names)
    return names
  }

  #resolved(item: ts.Symbol): ts.Symbol {
    return item.flags & ts.SymbolFlags.Alias ? this.#checker.getAliasedSymbol(item) : item
  }

  /**
   * The import type for a written name whose first part a package's import makes (`core.SomeType`, from
   * `import * as core from "zod/v4/core"`, is `import("zod/v4/core").SomeType`); nothing for any other.
   */
  #importedFrom(written: ts.EntityName | ts.Expression): string | undefined {
    const parts: string[] = []
    let first: ts.Node = written
    for (;;) {
      if (ts.isQualifiedName(first)) {
        parts.unshift(first.right.text)
        first = first.left
      } else if (ts.isPropertyAccessExpression(first)) {
        parts.unshift(first.name.text)
        first = first.expression
      } else break
    }
    const alias = this.#checker.getSymbolAtLocation(first)
    const declaration = alias && alias.flags & ts.SymbolFlags.Alias ? alias.declarations?.[0] : undefined
    const imported = declaration && importOf(declaration)
    if (!imported || imported.module.startsWith('.') || imported.module.startsWith('/')) return undefined
    return [`import(${JSON.stringify(imported.module)})`, ...imported.names, ...parts].join('.')
  }
}

/** The module an import declaration names and the names it imports from it: `Options` for `{Options as Local}`. */
function importOf(declaration: ts.Declaration): {module: string; names: string[]} | undefined {
  let names: string[]
  let clause: ts.Node | undefined
  if (ts.isImportSpecifier(declaration)) {
    names = [(declaration.propertyName ?? declaration.name).text]
    clause = declaration.parent.parent
  } else if (ts.isNamespaceImport(declaration)) {
    names = []
    clause = declaration.parent
  } else if (ts.isImportClause(declaration)) {
    names = ['default']
    clause = declaration
  } else return undefined
  const statement = clause.parent
  if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) return undefined
  return {module: statement.moduleSpecifier.text, names}
}
