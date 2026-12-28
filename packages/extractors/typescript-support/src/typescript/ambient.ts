// Syntax first: ambient types a program lacks. A types package that isn't installed (`@types/node`, listed in a
// tsconfig's `types`, referenced with `/// <reference types>`, or declared by a manifest whose `@types` TypeScript
// would include) removes what it adds to the globals, such as `Error.captureStackTrace`, and leaves no name that
// didn't resolve to mark. So a declaration whose bases reach a global is marked with what's missing instead, and
// records it as incomplete, so a comparison can't call a member it lacks removed
// (docs/design/typescript-public-api-syntax-first.md#ambient-types).
import path from 'node:path'
import ts from 'typescript'
import {globalBases} from './bases.js'
import type {Unresolved} from './unresolved.js'

/** The file TypeScript resolves a tsconfig's `types` from, in the tsconfig's directory. */
const INFERRED_TYPES_FILE = '__inferred type names__.ts'

/** The scope type packages are published under, and the separator that stands for a scoped package's `/` in one. */
const TYPES_SCOPE = '@types/'
const SCOPE_SEPARATOR = '__'

/** The manifest fields whose packages are installed beside it. */
const DEPENDENCY_FIELDS = ['dependencies', 'devDependencies', 'peerDependencies', 'optionalDependencies'] as const

/** How the repository's files are read: its root, whether a path is in it, and a file's text, if loaded. */
export interface AmbientFiles {
  root: string
  within: (file: string) => boolean
  lookup: (file: string) => string | undefined
}

/** A missing type reference directive, as marked: `types "node"`. */
const typesMark = (name: string): string => `types ${JSON.stringify(name)}`

/** A missing library reference, as marked: `lib "dom"`. */
const libMark = (name: string): string => `lib ${JSON.stringify(name)}`

/** The type reference directive a type package stands for: `@types/node` is `node`, `@types/scope__pkg` `@scope/pkg`. */
function directive(dependency: string): string {
  const name = dependency.slice(TYPES_SCOPE.length)
  return name.includes(SCOPE_SEPARATOR) ? `@${name.replace(SCOPE_SEPARATOR, '/')}` : name
}

/** The type packages a manifest's text declares, by directive, or none when it isn't one. */
function manifestTypes(text: string): string[] {
  let manifest: unknown
  try {
    manifest = JSON.parse(text)
  } catch {
    return []
  }
  if (typeof manifest !== 'object' || manifest === null) return []
  const fields = new Map<string, unknown>(Object.entries(manifest))
  return DEPENDENCY_FIELDS.flatMap(field => {
    const dependencies = fields.get(field)
    if (typeof dependencies !== 'object' || dependencies === null) return []
    return Object.keys(dependencies)
      .filter(name => name.startsWith(TYPES_SCOPE))
      .map(directive)
  })
}

/**
 * The type packages the manifests from `directory` up to the repository's root declare: those TypeScript includes from
 * the `node_modules/@types` beside them, once installed, when a tsconfig lists no `types`.
 */
function declaredTypes(directory: string, files: AmbientFiles): string[] {
  const found: string[] = []
  for (let current = directory; files.within(current); current = path.dirname(current)) {
    const text = files.lookup(path.join(current, 'package.json'))
    if (text !== undefined) found.push(...manifestTypes(text))
    if (current === files.root) break
  }
  return found
}

/**
 * The ambient types `program` asks for that aren't there, as marked (`types "node"`, `lib "dom"`), in text order: its
 * tsconfig's `types` that don't resolve, or, without `types` or `typeRoots`, the type packages its manifests declare
 * that TypeScript doesn't find installed, and the `/// <reference types>` and `/// <reference lib>` of its files that
 * don't resolve.
 */
export function missingAmbientTypes(program: ts.Program, host: ts.ModuleResolutionHost, files: AmbientFiles): string[] {
  const options = program.getCompilerOptions()
  const directory = typeof options.configFilePath === 'string' ? path.dirname(options.configFilePath) : files.root
  const resolves = (name: string, containing: string, mode?: ts.ResolutionMode): boolean =>
    ts.resolveTypeReferenceDirective(name, containing, options, host, undefined, undefined, mode).resolvedTypeReferenceDirective !==
    undefined
  const missing = new Set<string>()
  if (options.types) {
    for (const name of options.types) if (!resolves(name, path.join(directory, INFERRED_TYPES_FILE))) missing.add(typesMark(name))
  } else if (options.typeRoots === undefined) {
    const installed = new Set(ts.getAutomaticTypeDirectiveNames(options, host))
    for (const name of declaredTypes(directory, files)) if (!installed.has(name)) missing.add(typesMark(name))
  }
  const sources = program.getSourceFiles()
  const loaded = new Set(sources.map(file => path.basename(file.fileName)))
  for (const file of sources) {
    for (const reference of file.typeReferenceDirectives) {
      if (!resolves(reference.fileName, file.fileName, reference.resolutionMode)) missing.add(typesMark(reference.fileName))
    }
    for (const reference of file.libReferenceDirectives) {
      const name = reference.fileName.toLowerCase()
      if (!loaded.has(`lib.${name}.d.ts`)) missing.add(libMark(name))
    }
  }
  return [...missing].toSorted()
}

/**
 * Syntax first, where `symbol`'s bases reach a global type (`extends Error`) while `missing` ambient types aren't there:
 * one mark for each, at each place, as any of them may have added members through it. None when nothing is missing.
 */
export function ambientBases(checker: ts.TypeChecker, symbol: ts.Symbol, missing: readonly string[]): readonly Unresolved[] {
  if (missing.length === 0) return []
  else return globalBases(checker, symbol).flatMap(place => missing.map(name => ({...place, name})))
}
