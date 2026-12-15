import path from 'node:path'
import {
  AddsNothingAlone,
  analysisFailure,
  code,
  describeExport,
  entryModule,
  entrySource,
  evidence,
  exportedSymbols,
  extraction,
  ExtractorFailure,
  foundPackage,
  id,
  MemberNodes,
  native,
  resolve,
  selectTypeScript,
  slash,
  sort,
  toleratedErrors,
  toleratedWarning,
  apiEntries,
  wildcardReporters,
  type Diagnostic,
  type Entity,
  type Extraction,
  type ExtractorContext,
  type Json,
  type Warned,
} from '@githubnext/projections-typescript-support/api'
import {Flow, Passes, type Pass} from '../../decomposition.ts'
import {inTurn} from '../turns.ts'
import {analyzeNow, apiOptions, type Analysis, type Options} from './analysis.ts'
import {Api, ENTITY, NAMESPACE, RESERVED, type ApiFlow, type Export} from './api.ts'

/** A named step of typescript-public-api's composition. */
export type ApiPass = Pass<Api>

/** Finds the entry points: each package's `exports` (or `types`), or `inputs.entrypoints`. */
export const PASS_ENTRIES = 'entries'
/** Lists what each entry point exports, resolved through re-exports, without reading any declaration yet. */
export const PASS_EXPORTS = 'exports'
/** Reads each export's declaration and draws it: its signature and contract facts. */
export const PASS_DECLARATIONS = 'declarations'
/** Draws the public members of each drawn class and interface. */
export const PASS_MEMBERS = 'members'

/** The extraction's schema. */
export const SCHEMA = 'api/v0'
/** The ecosystem the extraction declares in its metadata. */
export const ECOSYSTEM = 'typescript'

/** An export's entity ID: its package, public subpath and exported name. */
export function exportId(pkg: string, subpath: string, name: string): string {
  return id(NAMESPACE, pkg, subpath, name)
}

/** What the built-in's own passes threw, as they threw it, whichever pass ran them. */
const ownFailures = new WeakSet<object>()

/**
 * One of the built-in's own passes: what it throws is marked as the built-in's, so it fails the extraction as it is,
 * while a pass that replaces it under its name fails as an extension's, unless what fails is the built-in's own pass
 * it runs.
 */
function own(name: string, body: (flow: ApiFlow) => void): ApiPass {
  return {
    name,
    run(flow: ApiFlow) {
      try {
        body(flow)
      } catch (error) {
        if (typeof error === 'object' && error !== null) ownFailures.add(error)
        throw error
      }
    },
  }
}

const entries = own(PASS_ENTRIES, flow => {
  flow.analysis.entries = apiEntries(flow.analysis.analysis.project)
})

const exports = own(PASS_EXPORTS, flow => {
  flow.analysis.exports = exportsOf(flow.analysis)
})

/**
 * Every name the entry points export, in their order, with the symbols spelled by name in signatures (`api.exported`
 * and `api.qualified`), which they set, and the entry points that export any (`api.listed`).
 */
export function exportsOf(api: Api): Export[] {
  const {project} = api.analysis
  const {exported, qualified} = exportedSymbols(project, api.entries)
  api.exported = exported
  api.qualified = qualified
  const found = api.entries.flatMap(entry => {
    const {checker} = entrySource(project, entry)
    const aliases = checker.getExportsOfModule(entryModule(project, entry))
    if (aliases.length) api.listed.add(entry)
    return aliases.map((alias): Omit<Export, 'reported'> => {
      const symbol = resolve(checker, alias)
      return {
        entry,
        name: alias.name,
        id: exportId(entry.pkg.name, entry.subpath, alias.name),
        checker,
        symbol,
        declaration: symbol?.valueDeclaration ?? symbol?.declarations?.[0],
      }
    })
  })
  return reporting(found)
}

/**
 * `found`, each export with whether its entry reports it among them alone (`Export.reported`): an export a pass left out
 * reports nothing, so the declaration it reported is reported by another that it kept.
 */
function reporting(found: readonly Omit<Export, 'reported'>[]): Export[] {
  const reports = wildcardReporters(found)
  return found.map(item => ({...item, reported: item.declaration === undefined || reports(item.entry, item.name, item.declaration)}))
}

const declarations = own(PASS_DECLARATIONS, flow => {
  // Which entry reports each declaration is decided again among the exports the passes kept.
  flow.analysis.exports = reporting(flow.analysis.exports)
  // Every surface a subpath reaches is compared, including one another subpath reports, so a wildcard subpath's
  // conflicting conditions still fail.
  const surfaces = new Map<string, string>()
  for (const item of flow.analysis.exports) declare(flow.analysis, item, surfaces)
})

/**
 * Read an export's declaration and draw it, unless an export with its ID is drawn or another entry reports it.
 * `surfaces` holds what each ID's exports declare: two that differ conflict.
 */
export function declare(api: Api, item: Export, surfaces: Map<string, string>): void {
  const {symbol, entry} = item
  const declaration = item.declaration ?? symbol?.declarations?.[0]
  if (symbol?.declarations === undefined || symbol.declarations.length === 0 || declaration === undefined) {
    throw new Error(`Cannot resolve public export ${code(`${entry.pkg.name}:${item.name}`)}; fix module diagnostics`)
  }
  const render = api.renderer(entry)
  // An unresolved type met while rendering an export is looked for in its declaration.
  const described = render.within(declaration, () => describeExport(item.checker, render, symbol, item.name, declaration))
  const surface = surfaces.get(item.id)
  if (surface !== undefined && surface !== described.surface) {
    throw new Error(
      `Conflicting public exports for ${code(`${entry.pkg.name}:${entry.subpath}:${item.name}`)}; give entrypoints distinct subpath keys`,
    )
  }
  surfaces.set(item.id, described.surface)
  if (api.has(item.id) || !item.reported) return
  const entity: Entity = {
    id: item.id,
    kind: described.isType ? ENTITY.type : ENTITY.export,
    label: item.name,
    data: {signature: described.signature, package: entry.pkg.name, subpath: entry.subpath, contract: described.contract},
    evidence: evidence(api.analysis.project, declaration),
    confidence: 'authoritative',
  }
  api.draw({exported: {...item, symbol, declaration}, description: described, entity})
}

const members = own(PASS_MEMBERS, flow => {
  for (const declaration of flow.analysis.declarations()) {
    if (declaration.description.structured) drawMembers(flow.analysis, declaration.entity.id)
  }
})

/** Draw the public members of a drawn class or interface: its properties and methods, constructor, indexes and calls. */
export function drawMembers(api: Api, parent: string): void {
  const drawn = api.declaration(parent)
  if (!drawn) throw new Error(`No drawn export ${code(parent)}`)
  const {exported, description} = drawn
  const render = api.renderer(exported.entry)
  const nodes = new MemberNodes(api.analysis.project, exported.checker, render, (from, member, symbol) => api.member(from, member, symbol))
  render.within(exported.declaration, () => nodes.add(parent, exported.symbol, exported.declaration, description.declared))
}

/** typescript-public-api's default composition. No input changes its passes; `options` keeps the shape a composition takes. */
export function defaults(_options: Options = {}): Passes<Api> {
  return new Passes([entries, exports, declarations, members])
}

/** A failure of an extension's pass, which names the pass and keeps what it threw as its cause. */
class PassFailure extends Error {
  constructor(name: string, cause: unknown) {
    super(`Pass ${JSON.stringify(name)} failed`, {cause})
    this.name = 'PassFailure'
  }
}

/**
 * Run each pass in order. A failure of the built-in's own passes is the extraction's failure as it is; another pass's,
 * even one named as the built-in's it replaces, names the pass.
 */
async function runPasses(flow: ApiFlow, passes: Passes<Api>): Promise<void> {
  for (const pass of passes.passes) {
    try {
      await pass.run(flow)
    } catch (error) {
      if (typeof error === 'object' && error !== null && ownFailures.has(error)) throw error
      throw new PassFailure(pass.name, error)
    }
  }
  flow.finish()
}

/**
 * What the compiler reported explains most failures of the built-in's passes to find the API: such a failure is
 * reported as the analysis failure it is, with why the API couldn't be found ahead of its explanation. An extension's
 * pass fails as it threw.
 */
function failed(analysis: Analysis, error: unknown): unknown {
  const {project, scoped} = analysis
  if (!project.errors.length || !(error instanceof Error) || error instanceof PassFailure) return error
  const failure = analysisFailure(project, project.errors, scoped)
  return new ExtractorFailure(failure.summary, failure.first, `${error.message}\n${failure.message}`, {cause: error})
}

/**
 * The extraction of what the passes drew, judged against the programs' errors: one in a file that declares the API, a
 * type it names or an entry point, a configuration or global error, or an unresolved type in it, fails the extraction,
 * since its types may be wrong; any other error is recorded as a limitation, as it doesn't reach them.
 */
function judged(api: Api, flow: ApiFlow): Warned<Extraction> {
  const {project, scoped} = api.analysis
  const drawn = api.entities()
  const entities = sort([...drawn, ...flow.graph.entities()])
  const relationships = sort([...api.relationships(), ...flow.graph.relationships()])
  const relative = (file: string): string => slash(path.relative(project.root, native(file)))
  // An entry point whose every export a pass left out declares none of the API.
  const kept = new Set(api.exports.map(item => item.entry))
  const declaring = new Set([
    ...api.entries.filter(entry => kept.has(entry) || !api.listed.has(entry)).map(entry => relative(entry.file)),
    ...drawn.flatMap(entity => (entity.evidence ?? []).map(item => item.source)),
    ...[...api.named()].map(relative),
  ])
  // A configuration, options or global error can change every type, so it is the API's too.
  const inApi = (diagnostic: (typeof project.errors)[number]): boolean =>
    diagnostic.file === undefined || diagnostic.file.fileName.endsWith('.json') || declaring.has(relative(diagnostic.file.fileName))
  const fatal = project.errors.filter(inApi)
  const unresolved = api.unresolved()
  if (unresolved.length || fatal.length) {
    throw analysisFailure(project, [...fatal, ...project.errors.filter(error => !inApi(error))], scoped, unresolved, fatal)
  }
  const limitations = [
    'Format conditions (`import`, `require`) are combined; conflicting surfaces require explicit subpath entrypoints. Other conditions reaching different sources are their own entries.',
    'Declaration merging and structural types use checker-visible public shape.',
  ]
  if (api.entries.some(entry => entry.wildcard)) {
    limitations.push(
      'A wildcard subpath (`./*`) reaches every module it matches, except tests and tooling directories under its pattern, but each declaration is reported once: under a subpath of its own when one exports it, else under the wildcard subpath of the module declaring it, else under the first that re-exports it.',
    )
  }
  const warnings: Diagnostic[] = []
  if (project.errors.length) {
    const limitation = toleratedErrors(project.root, project.errors)
    process.stderr.write(`Warning: ${limitation}\n`)
    limitations.push(limitation)
    warnings.push(toleratedWarning(project.root, project.errors))
  }
  const metadata: Record<string, Json> = {
    ecosystem: ECOSYSTEM,
    analysis: 'TypeScript checker public exports; implementation bodies and private members excluded',
    limitations,
    ...flow.metadata,
  }
  const result = extraction(SCHEMA, entities, relationships, metadata)
  return warnings.length ? {...result, warnings} : result
}

/** Run a composition over one analysis: the extraction, with the errors it tolerates as warnings beside it. */
export function run(analysis: Analysis, passes: Passes<Api>): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    selectTypeScript(analysis.compiler)
    return runNow(analysis, passes)
  })
}

async function runNow(analysis: Analysis, passes: Passes<Api>): Promise<Warned<Extraction>> {
  const api = new Api(analysis)
  const flow: ApiFlow = new Flow<Api>(api, RESERVED)
  try {
    await runPasses(flow, passes)
  } catch (error) {
    throw failed(analysis, error)
  }
  return judged(api, flow)
}

/** An extraction without declarations: a revision without the API's sources, or a tsconfig read alone that holds none. */
export function emptyExtraction(): Extraction {
  return extraction(SCHEMA, [], [], {ecosystem: ECOSYSTEM})
}

/**
 * Analyze and run: `compose` gets the definition's options and returns the composition, the default one unless given.
 * A grouped definition's tsconfig read alone (`context.only`) says which packages it read.
 */
export function extract(context: ExtractorContext, compose: (options: Options) => Passes<Api> = defaults): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    let analysis: Analysis
    try {
      analysis = await analyzeNow(context)
    } catch (error) {
      // A tsconfig of a group read alone that holds none of its API adds nothing to it.
      if (error instanceof AddsNothingAlone) return emptyExtraction()
      throw error
    }
    const result = await runNow(analysis, compose(apiOptions(context)))
    if (context.only === undefined) return result
    // Read alone, it says which packages it read, so the native CLI can hold the group to one directory per name.
    const packages = analysis.project.packages.filter(foundPackage).map(({name, directory}) => ({name, directory}))
    return {...result, metadata: {...result.metadata, packages}}
  })
}
