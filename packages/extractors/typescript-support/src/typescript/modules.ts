// The module each public API entry point exports: its file's, or the ambient module a bundle of declarations declares
// for it.
import path from 'node:path'
import ts from 'typescript'
import {code, native, slash, type Project} from './model.js'
import type {Entry} from './entries.js'

/** The source file of an entry point, and the checker of the program holding it. */
export function entrySource(project: Project, entry: Entry): Project['sources'][number] {
  const found = project.sources.find(item => native(item.source.fileName) === entry.file)
  if (!found) throw new Error(`Public API entrypoint ${code(slash(path.relative(project.root, entry.file)))} is not in the program`)
  return found
}

/** The module specifier an entry stands for: its package's name, followed by its subpath (without its conditions). */
function specifier(entry: Entry): string {
  const subpath = entry.subpath.replace(/ \([^()]*\)$/u, '')
  return subpath === '.' ? entry.pkg.name : `${entry.pkg.name}${subpath.replace(/^\./u, '')}`
}

/**
 * The module an entry point exports: its file's, or, for a bundle of ambient module declarations (a `.d.ts` of
 * `declare module "pkg" { … }` and `declare module "pkg/sub" { … }` blocks, as dts-buddy writes), the block that
 * declares the entry's own specifier, so each subpath reads its own block of the one file.
 */
export function entryModule(project: Project, entry: Entry): ts.Symbol {
  const {source, checker} = entrySource(project, entry)
  const own = checker.getSymbolAtLocation(source)
  if (own) return own
  const file = code(slash(path.relative(project.root, entry.file)))
  const declared = source.statements.flatMap(statement =>
    ts.isModuleDeclaration(statement) && ts.isStringLiteral(statement.name) ? [statement.name] : [],
  )
  const wanted = specifier(entry)
  const block = declared.find(name => name.text === wanted)
  const module = block && checker.getSymbolAtLocation(block)
  if (module) return module
  if (!declared.length) throw new Error(`Public API entrypoint ${file} is not an external module; add exports`)
  throw new Error(
    `Public API entrypoint ${file} declares ${[...new Set(declared.map(name => code(name.text)))].join(', ')}, but not ${code(wanted)}, the module its subpath ${code(entry.subpath)} stands for; declare it, or set \`inputs.entrypoints\``,
  )
}
