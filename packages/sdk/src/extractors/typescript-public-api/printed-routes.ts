// The `printed` stage's re-export hops: from an entry point to the module declaring an export, each `export … from` or
// `import` it passes printed and narrowed to that one name.
import type {Api} from './api.ts'
import {starPath, type Seen} from './internal-path.ts'
import {omitted, strippedDeclaration} from './internal.ts'
import path from 'node:path'
import type * as TypeScript from 'typescript'
import {slash} from '@githubnext/projections-typescript-support/api'
import {ELIDED_MODULE} from './constants.ts'
import {declares} from './printed-syntax.ts'

type Node = TypeScript.Node
type Statement = TypeScript.Statement

/**
 * One walk's state: its checker, the modules it has been through, the class it leads to, if nominal, and whether a hop
 * so far is type-only (`export type`, `export { type X }`, `import type`), leaving the export no value.
 */
interface Walk {
  readonly checker: TypeScript.TypeChecker
  readonly seen: Seen
  readonly nominal: TypeScript.Declaration | undefined
  typeOnly: boolean
}

/** The hops from an entry point to the module declaring an export, and whether one of them is type-only. */
export interface Route {
  readonly hops: string[]
  readonly typeOnly: boolean
}

export class Routes {
  readonly #ts: typeof TypeScript
  readonly #root: string
  readonly #print: (node: Node, file: TypeScript.SourceFile) => string

  readonly #api: Api
  constructor(api: Api, print: (node: Node, file: TypeScript.SourceFile) => string) {
    this.#api = api
    this.#ts = api.analysis.compiler
    this.#root = api.analysis.project.root
    this.#print = print
  }

  /**
   * The hops from `source` to the module declaring `name`. A class with private or protected members (`nominal`)
   * compares by where it is declared, so its hops keep that module.
   */
  route(checker: TypeScript.TypeChecker, source: TypeScript.SourceFile, name: string, nominal: TypeScript.Declaration | undefined): Route {
    const walk: Walk = {checker, seen: new Map(), nominal, typeOnly: false}
    const hops = this.#route(walk, source, name) ?? []
    return {hops, typeOnly: walk.typeOnly}
  }

  /** A file's path from the project, with `/`. */
  relative(file: string): string {
    return slash(path.relative(this.#root, path.resolve(file)))
  }

  #route(walk: Walk, source: TypeScript.SourceFile | TypeScript.ModuleBlock, name: string): string[] | undefined {
    const names = walk.seen.get(source) ?? new Map<string, undefined>()
    if (names.has(name)) return undefined
    names.set(name, undefined)
    walk.seen.set(source, names)
    // A local declaration or a local `export {local as name}` wins over every star export.
    const statements = source.statements.filter(statement => !strippedStatement(this.#api, walk.checker, statement))
    for (const statement of statements) {
      const local = this.#local(walk, statements, statement, name)
      if (local) return local
    }
    return this.#star(walk, statements, name)
  }

  /** The hops when `statement` exports `name` itself: by declaring it, by a named export, or as a namespace. */
  #local(walk: Walk, statements: readonly Statement[], statement: Statement, name: string): string[] | undefined {
    const ts = this.#ts
    // `export default Local` of an imported `Local` goes on through the import, which may be type-only.
    if (name === 'default' && ts.isExportAssignment(statement) && ts.isIdentifier(statement.expression)) {
      const imported = this.#imported(walk, statements, statement.expression.text)
      if (imported.length) return [this.#print(statement, statement.getSourceFile()), ...imported]
    }
    if (declares(ts, statement, name)) return []
    if (!ts.isExportDeclaration(statement) || !statement.exportClause) return undefined
    const clause = statement.exportClause
    if (ts.isNamespaceExport(clause)) return clause.name.text === name ? [this.#hop(walk, statement, clause)] : undefined
    const specifier = clause.elements.find(element => element.name.text === name)
    if (!specifier) return undefined
    if (ts.isTypeOnlyExportDeclaration(specifier)) walk.typeOnly = true
    const hop = this.#hop(walk, statement, ts.factory.updateNamedExports(clause, [specifier]))
    const imported = (specifier.propertyName ?? specifier.name).text
    if (statement.moduleSpecifier) return [hop, ...(this.#follow(walk, statement.moduleSpecifier, imported) ?? [])]
    return [hop, ...this.#imported(walk, statements, imported)]
  }

  /** The hops through the first `export * from` whose module exports `name`, a value one before a type-only one. */
  #star(walk: Walk, statements: readonly Statement[], name: string): string[] | undefined {
    // Block back edges without marking speculative routes as hops we actually printed.
    const seen: Seen = new Map()
    for (const [file, names] of walk.seen) seen.set(file, new Map(names))
    const {statement} = starPath(this.#api, walk.checker, statements, name, seen)
    if (!statement?.moduleSpecifier) return undefined
    return [this.#hop(walk, statement, undefined), ...(this.#follow(walk, statement.moduleSpecifier, name) ?? [])]
  }

  #follow(walk: Walk, specifier: TypeScript.Expression, name: string): string[] | undefined {
    const ts = this.#ts
    const target = walk.checker.getSymbolAtLocation(specifier)
    const declaration = target?.valueDeclaration ?? target?.declarations?.[0]
    if (!declaration) return undefined
    if (ts.isSourceFile(declaration)) return this.#route(walk, declaration, name)
    if (ts.isModuleDeclaration(declaration) && declaration.body && ts.isModuleBlock(declaration.body)) {
      return this.#route(walk, declaration.body, name)
    }
    return undefined
  }

  /** The import bringing `local` into a module, printed and narrowed, then the hops past the module it imports from. */
  #imported(walk: Walk, statements: readonly Statement[], local: string): string[] {
    const ts = this.#ts
    for (const statement of statements) {
      if (!ts.isImportDeclaration(statement) || !statement.importClause) continue
      const clause = statement.importClause
      const narrowed = (next: TypeScript.ImportClause) =>
        this.#print(
          ts.factory.updateImportDeclaration(
            statement,
            statement.modifiers,
            next,
            this.#specifier(walk, statement.moduleSpecifier),
            statement.attributes,
          ),
          statement.getSourceFile(),
        )
      if (clause.name?.text === local) {
        if (ts.isTypeOnlyImportDeclaration(clause)) walk.typeOnly = true
        const hop = narrowed(ts.factory.updateImportClause(clause, clause.phaseModifier, clause.name, undefined))
        return [hop, ...(this.#follow(walk, statement.moduleSpecifier, 'default') ?? [])]
      }
      const bindings = clause.namedBindings
      if (bindings && ts.isNamespaceImport(bindings) && bindings.name.text === local) {
        if (ts.isTypeOnlyImportDeclaration(clause)) walk.typeOnly = true
        return [narrowed(ts.factory.updateImportClause(clause, clause.phaseModifier, undefined, bindings))]
      }
      const element = bindings && ts.isNamedImports(bindings) ? bindings.elements.find(item => item.name.text === local) : undefined
      if (bindings && ts.isNamedImports(bindings) && element) {
        if (ts.isTypeOnlyImportDeclaration(element)) walk.typeOnly = true
        const hop = narrowed(
          ts.factory.updateImportClause(clause, clause.phaseModifier, undefined, ts.factory.updateNamedImports(bindings, [element])),
        )
        return [hop, ...(this.#follow(walk, statement.moduleSpecifier, (element.propertyName ?? element.name).text) ?? [])]
      }
    }
    return []
  }

  /** An export hop printed with `clause` and its module specifier as `#specifier` writes it; `export type` marks the walk. */
  #hop(walk: Walk, statement: TypeScript.ExportDeclaration, clause: TypeScript.NamedExportBindings | undefined): string {
    const ts = this.#ts
    if (statement.isTypeOnly) walk.typeOnly = true
    const specifier = statement.moduleSpecifier && this.#specifier(walk, statement.moduleSpecifier)
    return this.#print(
      ts.factory.updateExportDeclaration(statement, statement.modifiers, statement.isTypeOnly, clause, specifier, statement.attributes),
      statement.getSourceFile(),
    )
  }

  /**
   * A hop's module specifier: another package's or a public subpath (`pkg/sub`) as written; one of the package's own
   * modules `"<module>"`, as moving a declaration between them isn't an API change, unless the hops lead to a class with
   * private or protected members (`nominal`): then the file declaring it, from the project.
   */
  #specifier(walk: Walk, specifier: TypeScript.Expression): TypeScript.StringLiteral {
    const ts = this.#ts
    const written = ts.isStringLiteral(specifier) ? specifier.text : ELIDED_MODULE
    if (!written.startsWith('.')) return ts.factory.createStringLiteral(written)
    return ts.factory.createStringLiteral(walk.nominal ? this.relative(walk.nominal.getSourceFile().fileName) : ELIDED_MODULE)
  }
}

/** A local declaration, just like a named re-export, can mask a public star until emit. */
function strippedStatement(api: Api, checker: TypeScript.TypeChecker, statement: TypeScript.Statement): boolean {
  const ts = api.analysis.compiler
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.every(node => strippedDeclaration(api, checker, node))
  }
  return (ts.isExportDeclaration(statement) || ts.isDeclarationStatement(statement)) && omitted(api, checker, statement)
}
