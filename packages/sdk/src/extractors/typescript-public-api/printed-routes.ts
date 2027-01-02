// The `printed` stage's re-export hops: from an entry point to the module declaring an export, each `export … from` or
// `import` it passes printed and narrowed to that one name.
import path from 'node:path'
import type * as TypeScript from 'typescript'
import {isTypeOnlyExport, slash} from '@githubnext/projections-typescript-support/api'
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
  readonly seen: Set<Node>
  readonly nominal: TypeScript.Declaration | undefined
  assignment?: TypeScript.SourceFile
  typeOnly: boolean
}

/** The hops from an entry point to the module declaring an export, and whether one of them is type-only. */
export interface Route {
  readonly assignment?: TypeScript.SourceFile
  readonly hops: string[]
  readonly typeOnly: boolean
}

export class Routes {
  readonly #ts: typeof TypeScript
  readonly #root: string
  readonly #print: (node: Node, file: TypeScript.SourceFile) => string

  constructor(ts: typeof TypeScript, root: string, print: (node: Node, file: TypeScript.SourceFile) => string) {
    this.#ts = ts
    this.#root = root
    this.#print = print
  }

  /**
   * The hops from `source` to the module declaring `name`. A class with private or protected members (`nominal`)
   * compares by where it is declared, so its hops keep that module.
   */
  route(checker: TypeScript.TypeChecker, source: TypeScript.SourceFile, name: string, nominal: TypeScript.Declaration | undefined): Route {
    const walk: Walk = {checker, seen: new Set(), nominal, typeOnly: false}
    const hops = this.#route(walk, source, name) ?? []
    return {hops, typeOnly: walk.typeOnly, ...(walk.assignment ? {assignment: walk.assignment} : {})}
  }

  /** A file's path from the project, with `/`. */
  relative(file: string): string {
    return slash(path.relative(this.#root, path.resolve(file)))
  }

  #route(walk: Walk, source: TypeScript.SourceFile | TypeScript.ModuleBlock, name: string): string[] | undefined {
    if (walk.seen.has(source)) return undefined
    walk.seen.add(source)
    // A local declaration or a local `export {local as name}` wins over every star export.
    for (const statement of source.statements) {
      const local = this.#local(walk, source.statements, statement, name)
      if (local) return local
    }
    const module = walk.checker.getSymbolAtLocation(this.#ts.isSourceFile(source) ? source : source.parent.name)
    return this.#star(walk, source.statements, name, !!module && isTypeOnlyExport(walk.checker, module, name))
  }

  /** The hops when `statement` exports `name` itself: by declaring it, by a named export, or as a namespace. */
  #local(walk: Walk, statements: readonly Statement[], statement: Statement, name: string): string[] | undefined {
    const ts = this.#ts
    // `export default Local` of an imported `Local` goes on through the import, which may be type-only.
    if (name === 'default' && ts.isExportAssignment(statement) && ts.isIdentifier(statement.expression)) {
      const imported = this.#imported(walk, statements, statement.expression.text)
      if (imported.length) return [this.#print(statement, statement.getSourceFile()), ...imported]
      walk.assignment = statement.getSourceFile()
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
  #star(walk: Walk, statements: readonly Statement[], name: string, typeOnly: boolean): string[] | undefined {
    const ts = this.#ts
    const stars = typeOnly ? statements : statements.toSorted((a, b) => Number(typeOnlyStar(ts, a)) - Number(typeOnlyStar(ts, b)))
    for (const statement of stars) {
      if (!ts.isExportDeclaration(statement) || statement.exportClause || !statement.moduleSpecifier) continue
      const target = walk.checker.getSymbolAtLocation(statement.moduleSpecifier)
      if (!target || !walk.checker.getExportsOfModule(target).some(item => item.name === name)) continue
      return [this.#hop(walk, statement, undefined), ...(this.#follow(walk, statement.moduleSpecifier, name) ?? [])]
    }
    return undefined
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

/** Whether a statement is a type-only star export, `export type * from`. */
function typeOnlyStar(ts: typeof TypeScript, statement: Statement): boolean {
  return ts.isExportDeclaration(statement) && !statement.exportClause && statement.isTypeOnly
}
