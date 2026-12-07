import path from 'node:path'
import ts from 'typescript'
import {code, escape, slash, sourceExtension} from './model.js'
import {superseded} from './bundles.js'
import type {Unresolved} from './unresolved.js'
import type {SourceFiles} from './files.js'
import type {Hosts} from './hosts.js'

interface Configuration {
  /** The selected tsconfig it is, or a solution among them stands for it through references. */
  origin: string
  roots: string[]
  options: ts.CompilerOptions
  /** The projects it references, whose sources stand in for their unbuilt output. */
  references: readonly ts.ProjectReference[]
  /** Whether it is a solution: no files of its own, standing for the projects it references. */
  solution?: boolean
}

/** Cannot find module, its declarations, or its types. */
const UNRESOLVED_MODULE = new Set([2307, 2792, 7016])
/** No inputs were found in config file. */
const NO_INPUTS = 18003

function diagnosticText(root: string, diagnostics: readonly ts.Diagnostic[]): string {
  return diagnostics
    .slice(0, 20)
    .map(diagnostic => {
      const location =
        diagnostic.file && diagnostic.start !== undefined
          ? `${slash(path.relative(root, diagnostic.file.fileName))}:${diagnostic.file.getLineAndCharacterOfPosition(diagnostic.start).line + 1}: `
          : ''
      return escape(
        `${location}TS${diagnostic.code}: ${ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n').split(root).join('<repository>')}`,
      )
    })
    .join('\n')
}

/** Whether a source declares globals other files use without importing it: a declaration file, or `declare global`. */
const ambient = (file: string, text: string | undefined): boolean => /\.d\.[cm]?ts$/u.test(file) || /\bdeclare\s+global\b/u.test(text ?? '')

/**
 * A composite project's options without `composite`: nothing is emitted, so it need not list every file its roots
 * reach (TS6307). What `composite` implies stays: declarations, which options such as `declarationMap` require, and
 * the tsconfig's directory as `rootDir`, which lays its output out.
 */
function uncomposite(options: ts.CompilerOptions, directory: string): ts.CompilerOptions {
  if (!options.composite) return options
  return {...options, composite: false, declaration: options.declaration ?? true, rootDir: options.rootDir ?? directory}
}

/** The options of a program without a tsconfig. */
const defaults = (): ts.CompilerOptions => ({
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  strict: true,
  allowJs: true,
  skipLibCheck: true,
  noEmit: true,
  types: [],
})

/**
 * With entry points, each configuration's roots are the entry points it covers,
 * so the program holds only what they reach: a tsconfig's tests and scripts,
 * whose dependencies may not be installed, are neither parsed nor checked. Its
 * ambient declarations (a `deno.d.ts`) stay, since what they declare is used
 * without an import. With `owners`, an entry point belongs to its own tsconfig
 * only, and one without (or outside what its tsconfig includes, unless `adopt`)
 * gets the default options; without, an entry point no configuration covers
 * takes the first one's. With `adopt`, a selected tsconfig checks the entry
 * points it owns even where its `include` leaves them out, as a package's
 * tsconfig may leave out its hand-written declarations.
 */
function scopeToEntries(
  result: Configuration[],
  entries: string[],
  texts: Map<string, string>,
  owners?: Map<string, string>,
  adopt = false,
): void {
  const covered = new Set<string>()
  // A solution and the projects it references share their origin: an entry point no project of its owner includes is
  // adopted by the first of them that isn't the solution, which stands only for its references.
  const rootSets = new Map(result.map(configuration => [configuration, new Set(configuration.roots.map(root => path.resolve(root)))]))
  const includes = (configuration: Configuration, file: string): boolean => rootSets.get(configuration)?.has(file) ?? false
  const adopters = new Map<string, Configuration>()
  for (const configuration of result) {
    if (!configuration.solution && !adopters.has(configuration.origin)) adopters.set(configuration.origin, configuration)
  }
  const included = new Set(entries.filter(file => result.some(item => item.origin === owners?.get(file) && includes(item, file))))
  for (const configuration of result) {
    const files = rootSets.get(configuration) ?? new Set<string>()
    const owned = (file: string): boolean => owners?.get(file) === configuration.origin
    const adopted = (file: string): boolean =>
      owned(file) && (files.has(file) || (!included.has(file) && adopters.get(configuration.origin) === configuration))
    const own = entries.filter(file => (adopt && owners?.has(file) ? adopted(file) : files.has(file) && (!owners || owned(file))))
    configuration.roots = own.length ? [...own, ...[...files].filter(file => !own.includes(file) && ambient(file, texts.get(file)))] : []
    for (const file of own) covered.add(file)
  }
  const uncovered = entries.filter(file => !covered.has(file))
  const [first] = result
  if (uncovered.length && (!first || (owners && !adopt))) {
    result.push({origin: '', roots: uncovered, options: defaults(), references: []})
  } else if (first) {
    first.roots.push(...uncovered)
  }
  // A bundle of declarations (dts-buddy's) stands for the ambient sources it is built from (`superseded`).
  const entrySet = new Set(entries)
  for (const configuration of result) {
    const left = superseded(configuration.roots, entrySet, texts)
    if (left.size) configuration.roots = configuration.roots.filter(file => !left.has(file))
  }
}

/**
 * The configurations `configs` name; without any, one over the entry points or every source. A solution
 * configuration, which has no files of its own, stands for the projects it references. Any other configuration's
 * references are its dependencies: their sources stand in for their output, which may not be built.
 */
function configurations(
  files: SourceFiles,
  hosts: Hosts,
  configs: string[],
  entryFiles: string[],
  diagnostics: ts.Diagnostic[],
  owners?: Map<string, string>,
  adopt = false,
) {
  const {root, texts, aliases, within} = files
  const result: Configuration[] = []
  const visited = new Set<string>()
  const selected = new Set(configs.map(file => path.resolve(root, file)))
  const parseConfig = (file: string, origin: string): void => {
    if (visited.has(file)) return
    visited.add(file)
    const loaded = ts.readConfigFile(file, hosts.lookup)
    if (loaded.error) {
      diagnostics.push(loaded.error)
      return
    }
    const parsed = ts.parseJsonConfigFileContent(loaded.config, hosts.configHost, path.dirname(file), {noEmit: true}, file)
    // Entry points are the roots when given, so a configuration without inputs of its own is fine.
    diagnostics.push(...parsed.errors.filter(error => !(entryFiles.length && error.code === NO_INPUTS)))
    const references = parsed.projectReferences ?? []
    for (const reference of references) {
      if (!within(ts.resolveProjectReferencePath(reference))) {
        throw new Error('TypeScript project references must stay within the repository')
      }
    }
    const solution = !parsed.fileNames.length && references.length > 0
    result.push({origin, roots: parsed.fileNames, options: uncomposite(parsed.options, path.dirname(file)), references, solution})
    if (!parsed.fileNames.length) {
      // A referenced project that is selected too is its own origin: it is parsed when its turn comes.
      for (const reference of references) {
        const referenced = ts.resolveProjectReferencePath(reference)
        if (!selected.has(path.resolve(referenced))) parseConfig(referenced, origin)
      }
    }
  }
  for (const file of configs) parseConfig(path.resolve(root, file), path.resolve(root, file))
  if (configs.length && entryFiles.length) {
    scopeToEntries(
      result,
      entryFiles.map(file => path.resolve(root, file)),
      texts,
      owners,
      adopt,
    )
  }
  if (!configs.length) {
    result.push({
      origin: '',
      roots: entryFiles.length
        ? entryFiles.map(file => path.resolve(root, file))
        : [...texts.keys()].filter(
            file => sourceExtension.test(file) && !aliases.has(file) && !file.includes(`${path.sep}node_modules${path.sep}`),
          ),
      options: defaults(),
      references: [],
    })
  }
  return result
}

/**
 * The checked programs of the selected configurations (each entry point in its owner's, given `owners`). Each pass builds them
 * from the loaded texts and loads what the compiler asked for; the passes repeat
 * until resolution settles.
 */
export async function buildPrograms(
  files: SourceFiles,
  hosts: Hosts,
  configs: string[],
  entryFiles: string[],
  owners?: Map<string, string>,
  adopt = false,
): Promise<{programs: ts.Program[]; errors: ts.Diagnostic[]}> {
  // Loaded texts never change, so each configuration parses (and binds) a file once
  // across resolution passes, as the language service's document registry does.
  // Programs themselves are rebuilt: reusing one would keep its failed resolutions.
  const parsed = new Map<string, Map<string, ts.SourceFile>>()
  let programs: ts.Program[] = []
  let diagnostics: ts.Diagnostic[] = []
  let settled = false
  for (let iteration = 0; iteration < 64; iteration++) {
    files.clearRequests()
    diagnostics = []
    programs = configurations(files, hosts, configs, entryFiles, diagnostics, owners, adopt)
      .filter(configuration => configuration.roots.length)
      .map(configuration => {
        const key = JSON.stringify(configuration.options)
        const cache = parsed.get(key) ?? new Map<string, ts.SourceFile>()
        parsed.set(key, cache)
        return ts.createProgram({
          rootNames: configuration.roots,
          options: configuration.options,
          projectReferences: configuration.references,
          host: hosts.compilerHost(configuration.options, cache),
        })
      })
    if (await files.loadRequested()) continue
    // Checking is the expensive step, so it runs only once resolution has settled.
    // Should it ever consult a file resolution missed, the pass simply repeats.
    for (const program of programs) {
      diagnostics.push(...program.getOptionsDiagnostics(), ...program.getGlobalDiagnostics(), ...program.getSyntacticDiagnostics())
      diagnostics.push(...program.getSemanticDiagnostics())
    }
    if (!(await files.loadRequested())) {
      settled = true
      break
    }
  }
  if (!settled) {
    throw new Error('TypeScript module/config resolution exceeded 64 passes; simplify `inputs.tsconfigs` or check dependency cycles')
  }
  // Errors are judged once the public API is known: those in its declarations fail it (`analysisFailure`).
  return {programs, errors: diagnostics.filter(diagnostic => diagnostic.category === ts.DiagnosticCategory.Error)}
}

/** Where an unresolved type is written: `Missing` (src/index.d.ts:3), relative to the repository. */
function unresolvedText(root: string, items: readonly Unresolved[]): string {
  const place = (file: string): string => {
    const relative = slash(path.relative(root, file))
    return relative.startsWith('../') || path.isAbsolute(relative) ? path.basename(file) : relative
  }
  return items
    .map(item => ({...item, file: item.file && place(item.file)}))
    .toSorted((a, b) => (a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0)))
    .slice(0, 20)
    .map(item => `${code(item.name)}${item.file ? ` (${escape(item.file)}:${item.line})` : ''}`)
    .join(', ')
}

/**
 * Why analysis failed: `errors`, with what to do about them; `scoped` when entry points limit the program; and the
 * types the public API uses that didn't resolve, which TypeScript may not report (it doesn't check a declaration file
 * under `skipLibCheck`).
 */
export function analysisFailure(
  root: string,
  errors: readonly ts.Diagnostic[],
  scoped: boolean,
  unresolvedTypes: readonly Unresolved[] = [],
): Error {
  const unresolved = errors.some(diagnostic => UNRESOLVED_MODULE.has(diagnostic.code))
  // Without entry points the program is everything the tsconfig includes, so its tests and scripts fail it too.
  const guidance = [
    'Public API collection requires resolved dependencies and valid types.',
    ...(unresolved ? ["Some modules didn't resolve: install the repository's dependencies."] : []),
    ...(unresolvedTypes.length
      ? [
          `Types the public API uses didn't resolve: ${unresolvedText(root, unresolvedTypes)}. Install the dependencies that declare them, or fix the names; TypeScript reports no error for them in a declaration file it skips under \`skipLibCheck\`.`,
        ]
      : []),
    ...(scoped
      ? []
      : [
          'If the errors are in files the public API doesn\'t import, such as tests or scripts, set `inputs.entrypoints` to its source entry points (for example `{".": "src/index.ts"}`), so the program holds only what they import.',
        ]),
  ].join(' ')
  return new Error(
    `TypeScript analysis failed. Fix the project or select \`inputs.tsconfig\` or \`inputs.entrypoints\`. ${guidance}\n${diagnosticText(root, errors)}`,
  )
}

/** Errors outside the public API's declarations, as a limitation of the extraction: how many, and the first few. */
export function toleratedErrors(root: string, errors: readonly ts.Diagnostic[]): string {
  return `TypeScript reported ${errors.length} ${errors.length === 1 ? 'error' : 'errors'} outside the public API's declarations, which don't reach its types:\n${diagnosticText(root, errors.slice(0, 5))}`
}
