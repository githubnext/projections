// The ambient declarations a program lacks (see `ambient.ts`): what it asks for that isn't there and could add to the
// globals or to a dependency's declarations, as `metadata.missingAmbient` lists them
// (docs/design/typescript-public-api-syntax-first.md#ambient-types).
import path from 'node:path'
import ts from 'typescript'
import {
  declaresModule,
  moduleMark,
  noteMissingModule,
  pathMark,
  peerImport,
  peerMark,
  resolvesModule,
  specifiers,
} from './missing-modules.js'
import {resolutionCandidates} from './module-targets.js'
import {TYPES_SCOPE} from './public-specifier.js'

/** The file TypeScript resolves a tsconfig's `types` from, in the tsconfig's directory. */
const INFERRED_TYPES_FILE = '__inferred type names__.ts'

/** The directory under `node_modules` type packages are installed in. */
const TYPES_DIRECTORY = '@types'

/** The manifest fields whose packages are installed beside it. */
const DEPENDENCY_FIELDS = ['dependencies', 'devDependencies', 'peerDependencies', 'optionalDependencies'] as const

/** How the repository's files are read: its root, whether a path is in it, and a file's text, if loaded. */
export interface AmbientFiles {
  root: string
  within: (file: string) => boolean
  lookup: (file: string) => string | undefined
}

/** A missing type reference directive, as recorded: `types "node"`. */
const typesMark = (name: string): string => `types ${JSON.stringify(name)}`

/** A missing library reference, as recorded: `lib "dom"`. */
const libMark = (name: string): string => `lib ${JSON.stringify(name)}`

/**
 * The type packages a manifest's text declares, each by the directive TypeScript includes it as: its directory's name
 * under `@types`, so `@types/node` is `node` and `@types/scope__name` is `scope__name`.
 */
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
      .map(name => name.slice(TYPES_SCOPE.length))
  })
}

/** A type package a manifest declares: its directive, and the manifest's directory. */
interface Declared {
  name: string
  directory: string
}

/**
 * The type packages the manifests from `directory` up to the repository's root declare: those TypeScript includes from
 * the `node_modules/@types` a package manager installs them in, once installed, when a tsconfig lists no `types`.
 */
function declaredTypes(directory: string, files: AmbientFiles): Declared[] {
  const found: Declared[] = []
  for (let current = directory; files.within(current); current = path.dirname(current)) {
    const text = files.lookup(path.join(current, 'package.json'))
    if (text !== undefined) found.push(...manifestTypes(text).map(name => ({name, directory: current})))
    if (current === files.root) break
  }
  return found
}

/**
 * Whether TypeScript would include a type package a manifest in `directory` declares, once installed: always under the
 * default type roots, which are every `node_modules/@types` above the tsconfig; under explicit `typeRoots`, when one of
 * them is a `node_modules/@types` a package manager installs it in (beside the manifest or above it, hoisted).
 */
function included(declared: Declared, typeRoots: readonly string[] | undefined, files: AmbientFiles, directory: string): boolean {
  if (typeRoots === undefined) return true
  const roots = new Set(typeRoots.map(root => path.resolve(directory, root)))
  for (let current = declared.directory; files.within(current); current = path.dirname(current)) {
    if (roots.has(path.join(current, 'node_modules', TYPES_DIRECTORY))) return true
    if (current === files.root) break
  }
  return false
}

/**
 * What `program` asks for that isn't there and could add to the globals or to a dependency's declarations, as recorded
 * (`types "node"`, `lib "dom"`, `import("express-session")`, `peer "sass"`, `path "src/env.d.ts"`), in text order: its tsconfig's
 * `types` that don't resolve, or, without `types`, the type packages its manifests declare that TypeScript doesn't find
 * installed and would include (see `included`); the `/// <reference types>`, `/// <reference lib>` and `/// <reference
 * path>` of its files, and the root files, that aren't there; and the modules its files, a dependency's included, import
 * that don't resolve, as peers (`peer "sass"`) where only dependencies import them for their names (see `peerImport`).
 */
export function missingAmbientTypes(program: ts.Program, host: ts.ModuleResolutionHost, files: AmbientFiles): string[] {
  const options = program.getCompilerOptions()
  const directory = typeof options.configFilePath === 'string' ? path.dirname(options.configFilePath) : files.root
  const resolves = (name: string, containing: string, mode?: ts.ResolutionMode): boolean =>
    ts.resolveTypeReferenceDirective(name, containing, options, host, undefined, undefined, mode).resolvedTypeReferenceDirective !==
    undefined
  const missing = new Set<string>()
  const peers = new Set<string>()
  if (options.types) {
    for (const name of options.types) if (!resolves(name, path.join(directory, INFERRED_TYPES_FILE))) missing.add(typesMark(name))
  } else {
    const installed = new Set(ts.getAutomaticTypeDirectiveNames(options, host))
    for (const declared of declaredTypes(directory, files)) {
      if (!installed.has(declared.name) && included(declared, options.typeRoots, files, directory)) missing.add(typesMark(declared.name))
    }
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
  const checker = program.getTypeChecker()
  // A dependency's files count too: one that imports a module that isn't there may lose what that module adds.
  for (const file of sources.filter(item => !program.isSourceFileDefaultLibrary(item))) {
    for (const reference of file.referencedFiles) {
      const referenced = path.resolve(path.dirname(file.fileName), reference.fileName)
      if (!program.getSourceFile(referenced)) missing.add(pathMark(files, referenced))
    }
    for (const specifier of specifiers(file)) {
      const symbol = checker.getSymbolAtLocation(specifier)
      if (!declaresModule(symbol) && (symbol !== undefined || !resolvesModule(specifier, file, options, host))) {
        const mark = moduleMark(files, file, specifier.text, options)
        noteMissingModule(specifier, [mark, ...resolutionCandidates(files, file, specifier.text, options)].join(' '))
        if (peerImport(file, specifier)) peers.add(mark)
        else missing.add(mark)
      }
    }
  }
  for (const root of program.getRootFileNames()) if (!program.getSourceFile(root)) missing.add(pathMark(files, root))
  // A module dependencies import only for their names is a peer, unless anything imports it otherwise.
  for (const mark of peers) if (!missing.has(mark)) missing.add(peerMark(mark))
  return [...missing].toSorted()
}
