// Syntax first: the name to write for a declaration whose own name means something else where an annotation writes it
// (see `Shadows`), one that means the declaration wherever the API is read. In order:
// - a name the API exports it by, or a namespace around it (`WebSocket.MessageEvent`), that isn't shadowed there;
// - else the package the written name imports, as an import type (`import("zod/v4/core").SomeType`; an `export =`
//   module's default import is the module itself, `import("react").MouseEvent`);
// - else where it's declared: a module declared by name (`import("pkg").Event`), a dependency's file by the specifier
//   its package exposes it at (`import("react").KeyboardEvent`, though written through the UMD global `React`), or as
//   the source writes it where the package exposes no such file (a bundler's internal chunk); the repository's own
//   module file by the specifier the source writes or the path from the writing file (`import("./local.js").Socket`);
//   or the global scope (`globalThis.Event`).
import path from 'node:path'
import ts from 'typescript'
import {PublicSpecifiers, dependency} from './public-specifier.js'
import {entityText} from './syntax-nodes.js'

/** A module file's extension, and the one an import of it writes. */
const IMPORTED_EXTENSIONS: readonly (readonly [string, string])[] = [
  ['.d.mts', '.mjs'],
  ['.d.cts', '.cjs'],
  ['.d.ts', '.js'],
  ['.mts', '.mjs'],
  ['.cts', '.cjs'],
  ['.tsx', '.js'],
  ['.ts', '.js'],
]

/** Where a declaration is: the namespaces around it, outermost first, and what holds them. */
interface Place {
  readonly namespaces: readonly {readonly name: string; readonly symbol: ts.Symbol | undefined}[]
  readonly top: ts.SourceFile | ts.ModuleDeclaration | undefined
}

/** A name written as an entity name, split into its first identifier and the names after it. */
function partsOf(written: ts.EntityName | ts.Expression): {first: ts.Node; rest: string[]} {
  const rest: string[] = []
  let first: ts.Node = written
  for (;;) {
    if (ts.isQualifiedName(first)) {
      rest.unshift(first.right.text)
      first = first.left
    } else if (ts.isPropertyAccessExpression(first)) {
      rest.unshift(first.name.text)
      first = first.expression
    } else return {first, rest}
  }
}

/**
 * What an import declares a local name as: the module it names and the names it takes from it (`Options` for
 * `{Options as Local}`, `default` for a default import, none for a namespace import or `import x = require()`).
 */
function importOf(declaration: ts.Declaration): {specifier: ts.StringLiteral; names: string[]; whole: boolean} | undefined {
  if (ts.isImportEqualsDeclaration(declaration)) {
    const reference = declaration.moduleReference
    if (!ts.isExternalModuleReference(reference) || !ts.isStringLiteral(reference.expression)) return undefined
    return {specifier: reference.expression, names: [], whole: true}
  }
  let names: string[]
  let clause: ts.Node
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
  return {specifier: statement.moduleSpecifier, names, whole: !ts.isImportSpecifier(declaration)}
}

/** The name a module assigns with `export =`, if it does. */
function exportEquals(module: ts.Symbol | undefined): string | undefined {
  const assigned = module?.exports?.get(ts.InternalSymbolName.ExportEquals)?.declarations?.[0]
  return assigned && ts.isExportAssignment(assigned) && ts.isIdentifier(assigned.expression) ? assigned.expression.text : undefined
}

/** A module specifier that names a file relative to the one writing it. */
const relative = (specifier: string): boolean => specifier.startsWith('./') || specifier.startsWith('../')

/** How a module file is imported from `from`'s directory: a relative path, with the extension an import writes. */
function specifierOf(from: string, file: string): string {
  const packaged = file.lastIndexOf('/node_modules/')
  const [extension, imported] = IMPORTED_EXTENSIONS.find(([own]) => file.endsWith(own)) ?? ['', '']
  const target = `${file.slice(0, file.length - extension.length)}${imported}`
  if (packaged >= 0) return target.slice(packaged + '/node_modules/'.length).replace(/\.[cm]?js$/u, '')
  // A module specifier separates with `/` on every platform.
  const step = path.relative(path.dirname(from), target).split(path.sep).join('/')
  if (step.startsWith('.')) return step
  else return `./${step}`
}

export class Qualifier {
  readonly #checker: ts.TypeChecker
  readonly #means: (node: ts.Node, name: string) => ts.Symbol | undefined
  readonly #exportedName: (symbol: ts.Symbol) => string | undefined
  readonly #specifiers: PublicSpecifiers

  constructor(
    checker: ts.TypeChecker,
    means: (node: ts.Node, name: string) => ts.Symbol | undefined,
    exportedName: (symbol: ts.Symbol) => string | undefined,
    read: (fileName: string) => string | undefined,
  ) {
    this.#checker = checker
    this.#means = means
    this.#exportedName = exportedName
    this.#specifiers = new PublicSpecifiers(read)
  }

  /** The name to write for `symbol`, written `written` at `node`, where its own name means something else. */
  name(node: ts.Node, symbol: ts.Symbol, written: ts.EntityName | ts.Expression): string {
    const place = this.#placeOf(symbol)
    return this.#exported(node, symbol, place) ?? this.#imported(written) ?? this.#declared(node, symbol, written, place)
  }

  /** A name the API exports `symbol` or a namespace around it by, which means it at `node`. */
  #exported(node: ts.Node, symbol: ts.Symbol, place: Place): string | undefined {
    const levels = [...place.namespaces, {name: symbol.name, symbol}]
    for (let index = levels.length - 1; index >= 0; index--) {
      const level = levels[index]
      const exported = level?.symbol && this.#exportedName(level.symbol)
      if (!level?.symbol || exported === undefined) continue
      const found = this.#means(node, exported)
      if (found === undefined || found === level.symbol) return [exported, ...levels.slice(index + 1).map(item => item.name)].join('.')
    }
    return undefined
  }

  /** The import type for a written name whose first part a package's import makes; nothing for any other. */
  #imported(written: ts.EntityName | ts.Expression): string | undefined {
    const {first, rest} = partsOf(written)
    const imported = this.#importOf(first)
    if (!imported || relative(imported.specifier.text) || imported.specifier.text.startsWith('/')) return undefined
    const names = imported.whole && exportEquals(this.#checker.getSymbolAtLocation(imported.specifier)) ? [] : imported.names
    return [`import(${JSON.stringify(imported.specifier.text)})`, ...names, ...rest].join('.')
  }

  /** Where `symbol` is declared, as a module or the global scope names it. */
  #declared(node: ts.Node, symbol: ts.Symbol, written: ts.EntityName | ts.Expression, place: Place): string {
    const names = [...place.namespaces.map(item => item.name), symbol.name]
    const {top} = place
    if (top === undefined) return `globalThis.${names.join('.')}`
    const module = this.#checker.getSymbolAtLocation(ts.isSourceFile(top) ? top : top.name)
    // An `export =` module's own namespace is the module: its members are the module's.
    const inner = names[0] === exportEquals(module) ? names.slice(1) : names
    const specifier = ts.isSourceFile(top) ? this.#fileSpecifier(node, written, top) : top.name.text
    // A file no import reaches is written as the source writes it: no other spelling resolves.
    if (specifier === undefined) return entityText(written)
    return [`import(${JSON.stringify(specifier)})`, ...inner].join('.')
  }

  /**
   * How the writing file names a module file: a dependency's by the specifier its package exposes it at (nothing where
   * it exposes none); the repository's own as the writing file's import of it writes it, else by the path to it.
   */
  #fileSpecifier(node: ts.Node, written: ts.EntityName | ts.Expression, file: ts.SourceFile): string | undefined {
    if (dependency(file.fileName)) return this.#specifiers.of(file.fileName)
    const imported = this.#importOf(partsOf(written).first)
    const module = imported && this.#checker.getSymbolAtLocation(imported.specifier)
    if (imported && module && module === this.#checker.getSymbolAtLocation(file)) return imported.specifier.text
    return specifierOf(node.getSourceFile().fileName, file.fileName)
  }

  /** The import a name written at `first` refers to, if it is an import's local name. */
  #importOf(first: ts.Node): ReturnType<typeof importOf> {
    const alias = this.#checker.getSymbolAtLocation(first)
    const declaration = alias && alias.flags & ts.SymbolFlags.Alias ? alias.declarations?.[0] : undefined
    return declaration && importOf(declaration)
  }

  /** The namespaces around a declaration, and the module or file that holds them (nothing for the global scope). */
  #placeOf(symbol: ts.Symbol): Place {
    const namespaces: {name: string; symbol: ts.Symbol | undefined}[] = []
    for (let at = symbol.declarations?.[0]?.parent; at !== undefined; at = at.parent) {
      if (ts.isSourceFile(at)) return {namespaces, top: ts.isExternalModule(at) ? at : undefined}
      if (!ts.isModuleDeclaration(at)) continue
      if (ts.isStringLiteral(at.name)) return {namespaces, top: at}
      if (at.flags & ts.NodeFlags.GlobalAugmentation) return {namespaces, top: undefined}
      namespaces.unshift({name: at.name.text, symbol: this.#checker.getSymbolAtLocation(at.name)})
    }
    return {namespaces, top: undefined}
  }
}
