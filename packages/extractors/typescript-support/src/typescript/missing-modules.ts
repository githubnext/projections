// What a program's files import that isn't there, as `missingAmbientTypes` records it: a module that didn't resolve,
// or that resolved to what TypeScript reads no declarations from, and a referenced file that isn't there, each written
// as the repository names it and never by a host path.
import path from 'node:path'
import ts from 'typescript'
import type {AmbientFiles} from './missing-ambient.js'
import {importsTarget, pathTarget, repositoryPath} from './module-targets.js'
import {importedModule} from './printing.js'

/** Whether a file is a dependency's JavaScript, which TypeScript reads no declarations from. */
const dependencyScript = (fileName: string): boolean => fileName.includes('/node_modules/') && /\.[cm]?jsx?$/u.test(fileName)

/**
 * The module specifiers a file names: its imports and re-exports (`import "x"`, `export … from "x"`,
 * `import x = require("x")`), and, as the compiler lists them, its import types (`import("x").T`), dynamic imports and
 * `require` calls.
 */
export function specifiers(file: ts.SourceFile): readonly ts.StringLiteralLike[] {
  // The compiler's own list of what a file imports, which no public API gives.
  const listed = (file as ts.SourceFile & {imports?: readonly ts.StringLiteralLike[]}).imports
  // Those it synthesizes (a JSX runtime, `tslib`) are written nowhere.
  if (listed !== undefined) return listed.filter(item => item.pos >= 0)
  return file.statements.flatMap(statement => {
    if ((ts.isImportDeclaration(statement) || ts.isExportDeclaration(statement)) && statement.moduleSpecifier) {
      return ts.isStringLiteral(statement.moduleSpecifier) ? [statement.moduleSpecifier] : []
    } else if (ts.isImportEqualsDeclaration(statement) && ts.isExternalModuleReference(statement.moduleReference)) {
      const reference = statement.moduleReference.expression
      return ts.isStringLiteral(reference) ? [reference] : []
    } else return []
  })
}

/**
 * Whether a module resolves to a file, though the checker has no symbol for it: the package's own JavaScript without
 * declarations, which declares nothing ambient. A dependency's JavaScript stands in for declarations that aren't there.
 */
export function resolvesModule(
  specifier: ts.StringLiteralLike,
  file: ts.SourceFile,
  options: ts.CompilerOptions,
  host: ts.ModuleResolutionHost,
): boolean {
  const mode = ts.getModeForUsageLocation(file, specifier, options)
  const resolved = ts.resolveModuleName(specifier.text, file.fileName, options, host, undefined, undefined, mode).resolvedModule
  return resolved !== undefined && !dependencyScript(resolved.resolvedFileName)
}

/**
 * A missing module, as recorded: `import("express-session")`; a relative one by its path from the repository's root
 * (`import("./src/a/aug.js")`), since the same spelling in two directories is two modules.
 */
export function moduleMark(files: AmbientFiles, file: ts.SourceFile, name: string, options: ts.CompilerOptions): string {
  const aliased = pathTarget(options, name) ?? importsTarget(files, file.fileName, name)
  if (!name.startsWith('.') && !path.isAbsolute(name) && aliased === undefined) return `import(${JSON.stringify(name)})`
  const target = aliased ?? path.resolve(path.dirname(file.fileName), name)
  const within = repositoryPath(files, target)
  return `import(${JSON.stringify(within === undefined ? importedModule(target) : `./${within}`)})`
}

/**
 * Whether a module the checker found is what TypeScript reads declarations from: not JavaScript without declarations,
 * nor a shorthand `declare module "x";`, which stand in for a module whose declarations aren't there.
 */
export function declaresModule(symbol: ts.Symbol | undefined): boolean {
  if (symbol === undefined) return false
  const declarations = symbol.declarations ?? []
  const shorthand = declarations.length > 0 && declarations.every(item => ts.isModuleDeclaration(item) && item.body === undefined)
  return !shorthand && declarations.some(item => !ts.isSourceFile(item) || item.isDeclarationFile || !dependencyScript(item.fileName))
}

/** A missing file, as recorded: `path "src/env.d.ts"`, relative to the repository, or by its name outside it. */
export const pathMark = (files: AmbientFiles, file: string): string =>
  `path ${JSON.stringify(repositoryPath(files, file) ?? path.basename(file))}`

/**
 * Whether a dependency's declarations import a module only for its names (an optional peer, `import type {Options}
 * from "sass"` in a bundler's declarations): what the package's own files import, however they import it, a
 * dependency's re-export of it, and a side-effect import anywhere (`import "aug"`) may stand for a module that adds to
 * others; a peer's names are its own.
 */
export function peerImport(file: ts.SourceFile, specifier: ts.StringLiteralLike): boolean {
  if (!file.fileName.includes('/node_modules/')) return false
  const parent = specifier.parent
  // A re-export passes the module's names on as the dependency's own, so the module is part of what it is.
  if (ts.isImportDeclaration(parent)) return parent.importClause !== undefined
  else if (ts.isExternalModuleReference(parent)) return true
  else return ts.isLiteralTypeNode(parent) && ts.isImportTypeNode(parent.parent)
}

/** A module only dependencies import for their names (see `peerImport`), as recorded: `peer "sass"`. */
export const peerMark = (mark: string): string => `peer ${mark.slice('import('.length, -1)}`

/** Where each module specifier that didn't resolve would have resolved, as `moduleMark` writes it, kept while its node is. */
const missingAt = new WeakMap<ts.Node, string>()

/** Record where a specifier that didn't resolve would have resolved (see `missingModuleAt`). */
export function noteMissingModule(specifier: ts.StringLiteralLike, mark: string): void {
  missingAt.set(specifier, mark)
}

/**
 * Where a module specifier that didn't resolve would have resolved, as `moduleMark` writes it
 * (`import("./src/old.ts")` for `@api`, through `paths`), or nothing for one that resolved: what it asks for, when
 * the configuration changes where it points.
 */
export const missingModuleAt = (specifier: ts.Node): string | undefined => missingAt.get(specifier)
