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
  ExtractorError,
  foundPackage,
  hasRuntimeSurface,
  id,
  isTypeOnlyExport,
  MemberNodes,
  native,
  resolve,
  selectTypeScript,
  slash,
  sort,
  ignoredTypes,
  ignoredWarning,
  toleratedErrors,
  toleratedErrorsText,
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
import {Context, implementationOf, slotOf, Pipeline, type Stage, type StageName, stageNames} from '../../extractor/pipeline.ts'
import {inTurn} from '../turns.ts'
import {analyzeNow, type Analysis} from './analysis.ts'
import {needsPublication, published} from './published.ts'
import {options, type Options} from './options.ts'
import {Api, ENTITY, NAMESPACE, RESERVED, type ApiContext, type Export} from './api.ts'
import {strippedInternal, strippedMember} from './internal.ts'
import {withoutInternal} from './internal-facts.ts'
import {newReporters, strippedExport} from './internal-exports.ts'
import {withoutInternalEnumMembers} from './internal-enums.ts'

/** A named step of typescript-public-api's composition. */
export type ApiStage = Stage<Api>

/** typescript-public-api's stage names, each `typescript-public-api/` and the stage's own name. */
export const TYPESCRIPT_PUBLIC_API = stageNames('typescript-public-api', {
  /** Finds the entry points: each package's `exports` (or `types`), or `inputs.entrypoints`. */
  ENTRIES: 'entries',
  /** Lists what each entry point exports, resolved through re-exports, without reading any declaration yet. */
  EXPORTS: 'exports',
  /** Reads each export's declaration and draws it: its signature and contract facts. */
  DECLARATIONS: 'declarations',
  /** Draws the public members of each drawn class and interface. */
  MEMBERS: 'members',
  /**
   * Under a tsconfig that sets `stripInternal`, leaves out the exports and members marked `@internal` that the compiler
   * leaves out of the declaration files it emits, so they are never the package's API.
   */
  STRIP_INTERNAL: 'strip-internal',
  /**
   * Records each drawn entity's declaration as TypeScript's declaration emit prints it (`contract.printed`), so a change
   * the other facts miss still shows. Not in `defaults(options)` yet: `printed()` composes it.
   */
  PRINTED: 'printed',
})

/** The extraction's schema. */
export const SCHEMA = 'api/v0'
/** The ecosystem the extraction declares in its metadata. */
export const ECOSYSTEM = 'typescript'

/** An export's entity ID: its package, public subpath and exported name. */
export function exportId(pkg: string, subpath: string, name: string): string {
  return id(NAMESPACE, pkg, subpath, name)
}

/** What the built-in's own stages threw, as they threw it, whichever stage ran them. */
const ownFailures = new WeakSet<object>()
const builtIns = new WeakMap<object, StageName>()
type DrawStep =
  | {kind: 'declarations'; items: Export[]}
  | {kind: 'declare'; item: Export; group: Map<string, string>; queue?: Export[]}
  | {kind: 'members'}
  | {kind: 'drawMembers'; parent: string}
  | {kind: 'remove'; id: string}

interface SourceDraw {
  exports?: Export[]
  // Replay built-in draws, member passes and removals in execution order so
  // draws after members stay declaration-only and cannot resurrect withdrawals.
  steps: DrawStep[]
  originals: Set<string>
  conflict?: Error
  refreshPrint?: () => void
  data: Map<string, Entity['data']>
}

interface RunLifecycle {
  readonly context: ApiContext
  readonly raw: Analysis
  current: Analysis
  mode: 'source-only' | 'await-demand' | 'published'
  publishedEntries?: readonly Export['entry'][] | undefined
  coveredEntries?: ReadonlySet<Export['entry']> | undefined
  publishError?: unknown
  failedEntries?: readonly Export['entry'][] | undefined
  fallbackOutputs?: string | undefined
  stripError?: unknown
  inEntries: boolean
  hasEntriesAhead: boolean
  completedEntries: boolean
  beforeExports: boolean
  inDrawSlot: boolean
  deferredStrip: boolean
}

const draws = new WeakMap<Api, SourceDraw>()
const lifecycles = new WeakMap<Api, RunLifecycle>()
const publishedViews = new WeakSet<Api>()
const pendingStrip = new WeakSet<Api>()

function baseAnalysis(api: Api): Analysis {
  return lifecycles.get(api)?.raw ?? api.analysis
}

function requiresPublication(api: Api): boolean {
  return baseAnalysis(api).project.programs.some(needsPublication)
}

function sourceDraw(api: Api): SourceDraw | undefined {
  const existing = draws.get(api)
  if (existing) return existing
  if (publishedViews.has(api) || !requiresPublication(api)) return undefined
  const remove = api.remove.bind(api)
  api.remove = (entityId: string) => {
    draws.get(api)?.steps.push({kind: 'remove', id: entityId})
    remove(entityId)
  }
  const created: SourceDraw = {
    steps: [],
    data: new Map(),
    originals: new Set(),
  }
  draws.set(api, created)
  return created
}

// Only the built-in printer subscribes. Never invoke a user stage twice.
export function onPublish(api: Api, refresh: () => void): void {
  const draw = sourceDraw(api)
  if (draw) draw.refreshPrint = refresh
}

// Carry extension fields, not the source contract enclosing them. Arrays are
// compiler facts: their elements can disappear or change identity on emit.
function record(value: unknown): value is Record<string, Json> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function annotations(original: unknown, previous: unknown, fresh: unknown): void {
  if (!record(original) || !record(previous) || !record(fresh)) return
  for (const [key, value] of Object.entries(previous)) {
    if (!Object.hasOwn(original, key) && !Object.hasOwn(fresh, key)) Object.assign(fresh, {[key]: value})
    else if (Object.hasOwn(original, key) && Object.hasOwn(fresh, key)) annotations(original[key], value, fresh[key])
  }
}

/**
 * One of the built-in's own stages: what it throws is marked as the built-in's, so it fails the extraction as it is,
 * while a stage that replaces it under its name fails as an extension's, unless what fails is the built-in's own stage
 * it runs.
 */
function own(name: StageName, body: (context: ApiContext) => void): ApiStage {
  const stage: ApiStage = {
    name,
    run(context: ApiContext) {
      try {
        body(context)
      } catch (error) {
        if (typeof error === 'object' && error !== null) ownFailures.add(error)
        throw error
      }
    },
  }
  builtIns.set(stage.run, name)
  return stage
}

/** The entries stage (`TYPESCRIPT_PUBLIC_API.ENTRIES`): each package's entry points, or `inputs.entrypoints`. */
export function entries(): ApiStage {
  return own(TYPESCRIPT_PUBLIC_API.ENTRIES, context => {
    context.analysis.entries = apiEntries(baseAnalysis(context.analysis).project)
  })
}

/**
 * The exports stage (`TYPESCRIPT_PUBLIC_API.EXPORTS`): what each entry point exports (`exportsOf`). Not `exports`,
 * which CommonJS reserves.
 */
export function exportsStage(): ApiStage {
  return own(TYPESCRIPT_PUBLIC_API.EXPORTS, context => {
    context.analysis.exports = exportsOf(context.analysis)
  })
}

/**
 * Every name the entry points export, in their order, with the symbols spelled by name in signatures (`api.exported`
 * and `api.qualified`), which they set, and the entry points that export any (`api.listed`).
 */
export function exportsOf(api: Api): Export[] {
  demandPublish(api, true)
  const {project} = api.analysis
  const {exported, qualified} = exportedSymbols(project, api.entries)
  api.exported = exported
  api.qualified = qualified
  const found = api.entries.flatMap(entry => {
    const {checker} = entrySource(project, entry)
    const module = entryModule(project, entry)
    const aliases = checker.getExportsOfModule(module)
    if (aliases.length) api.listed.add(entry)
    return aliases.map((alias): Omit<Export, 'reported'> => {
      const symbol = resolve(checker, alias)
      const typeOnly = hasRuntimeSurface(symbol) && isTypeOnlyExport(checker, module, alias.name)
      return {
        entry,
        name: alias.name,
        id: exportId(entry.pkg.name, entry.subpath, alias.name),
        checker,
        symbol,
        declaration: symbol?.valueDeclaration ?? symbol?.declarations?.[0],
        ...(typeOnly ? {typeOnly: true} : {}),
      }
    })
  })
  const exports = reporting(found)
  const draw = sourceDraw(api)
  if (draw) draw.exports = [...exports]
  return exports
}

// A queue entry carries a computed flag. A caller-supplied copy can instead
// specify its own reporting choice, which replay must respect.
const reporterQueues = new WeakMap<Export, Export[]>()

/**
 * `found`, each export with whether its entry reports it among them alone (`Export.reported`): an export a stage left out
 * reports nothing, so the declaration it reported is reported by another that it kept.
 */
function reporting(found: readonly Omit<Export, 'reported'>[]): Export[] {
  const reports = wildcardReporters(found)
  const items = found.map(item => {
    const reported = item.declaration === undefined || reports(item.entry, item.name, item.declaration, item.typeOnly)
    return {...item, reported}
  })
  const snapshot = [...items]
  for (const item of items) reporterQueues.set(item, snapshot)
  return items
}

function hasActiveChecker(api: Api, checker: Export['checker']): boolean {
  return api.analysis.project.programs.some(program => program.getTypeChecker() === checker)
}

function resolvePublishedExport(api: Api, item: Export): Export | undefined {
  const {project} = api.analysis
  if (api.exported.size === 0 && api.qualified.size === 0 && api.entries.length > 0) {
    const {exported, qualified} = exportedSymbols(project, api.entries)
    api.exported = exported
    api.qualified = qualified
  }
  const matchedEntry =
    api.entries.find(candidate => candidate === item.entry) ??
    api.entries.find(
      candidate =>
        candidate.pkg.name === item.entry.pkg.name && candidate.subpath === item.entry.subpath && candidate.file === item.entry.file,
    )
  if (!matchedEntry) return undefined
  const {checker} = entrySource(project, matchedEntry)
  const module = entryModule(project, matchedEntry)
  const alias = checker.getExportsOfModule(module).find(candidate => candidate.name === item.name)
  if (!alias) return undefined
  const symbol = resolve(checker, alias)
  const typeOnly = hasRuntimeSurface(symbol) && isTypeOnlyExport(checker, module, alias.name)
  return {
    entry: matchedEntry,
    name: alias.name,
    id: item.id,
    checker,
    symbol,
    declaration: symbol?.valueDeclaration ?? symbol?.declarations?.[0],
    ...(typeOnly ? {typeOnly: true} : {}),
    reported: item.reported,
  }
}

/** The declarations stage (`TYPESCRIPT_PUBLIC_API.DECLARATIONS`): each export's declaration, drawn (`declare`). */
export function declarations(): ApiStage {
  return own(TYPESCRIPT_PUBLIC_API.DECLARATIONS, context => {
    const api = context.analysis
    demandPublish(api)
    if (publishedViews.has(api) && api.exports.some(item => !hasActiveChecker(api, item.checker))) {
      api.exports = api.exports.flatMap(item => {
        if (hasActiveChecker(api, item.checker)) return [item]
        const mapped = resolvePublishedExport(api, item)
        if (mapped) return [mapped]
        return []
      })
    }
    // Which entry reports each declaration is decided again among the exports the stages kept.
    api.exports = reporting(api.exports)
    const draw = sourceDraw(api)
    if (draw) {
      draw.steps.push({kind: 'declarations', items: [...api.exports]})
    }
    // Every surface a subpath reaches is compared, including one another subpath reports, so a wildcard subpath's
    // conflicting conditions still fail.
    const surfaces = new Map<string, string>()
    for (const item of api.exports) drawExport(api, item, surfaces)
  })
}

/**
 * Read an export's declaration and draw it, unless an export with its ID is drawn or another entry reports it.
 * `surfaces` holds what each ID's exports declare: two that differ conflict.
 */
export function declare(api: Api, item: Export, surfaces: Map<string, string>): void {
  demandPublish(api)
  let target = item
  if (publishedViews.has(api) && !hasActiveChecker(api, item.checker)) {
    const mapped = resolvePublishedExport(api, item)
    if (!mapped) return
    target = mapped
  }
  const queue = reporterQueues.get(item)
  sourceDraw(api)?.steps.push({kind: 'declare', item: {...target}, group: surfaces, ...(queue && {queue})})
  drawExport(api, target, surfaces)
}

function drawExport(api: Api, item: Export, surfaces: Map<string, string>): void {
  const draw = draws.get(api)
  const {symbol, entry} = item
  const declaration = item.declaration ?? symbol?.declarations?.[0]
  if (symbol?.declarations === undefined || symbol.declarations.length === 0 || declaration === undefined) {
    throw new Error(`Cannot resolve public export ${code(`${entry.pkg.name}:${item.name}`)}; fix module diagnostics`)
  }
  const render = api.renderer(entry)
  const sources = new Set(api.analysis.project.sources.map(({source}) => native(source.fileName)))
  // An unresolved type met while rendering an export is looked for in its declaration.
  const described = render.within(declaration, () =>
    describeExport(item.checker, render, symbol, item.name, declaration, Boolean(item.typeOnly), sources),
  )
  const surface = surfaces.get(item.id)
  if (surface !== undefined && surface !== described.surface) {
    const conflict = new Error(
      `Conflicting public exports for ${code(`${entry.pkg.name}:${entry.subpath}:${item.name}`)}; give entrypoints distinct subpath keys`,
    )
    // Emit can remove the only difference. Keep this error unless publication rechecks the selected surfaces.
    if (!draw || !pendingStrip.has(api)) throw conflict
    draw.conflict ??= conflict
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
  draw?.originals.add(entity.id)
  draw?.data.set(entity.id, structuredClone(entity.data))
}

/** The members stage (`TYPESCRIPT_PUBLIC_API.MEMBERS`): the public members of each drawn class and interface. */
export function members(): ApiStage {
  return own(TYPESCRIPT_PUBLIC_API.MEMBERS, context => {
    const api = context.analysis
    if (api.declarations().length > 0) demandPublish(api)
    if (api.declarations().length > 0 || draws.has(api)) sourceDraw(api)?.steps.push({kind: 'members'})
    for (const declaration of api.declarations()) {
      if (declaration.description.structured) drawMembersOf(api, declaration.entity.id)
    }
  })
}

/** Draw the public members of a drawn class or interface: its properties and methods, constructor, indexes and calls. */
export function drawMembers(api: Api, parent: string): void {
  demandPublish(api)
  sourceDraw(api)?.steps.push({kind: 'drawMembers', parent})
  drawMembersOf(api, parent)
}

function drawMembersOf(api: Api, parent: string): void {
  const drawn = api.declaration(parent)
  if (!drawn) throw new Error(`No drawn export ${code(parent)}`)
  const {exported, description} = drawn
  const render = api.renderer(exported.entry)
  const draw = draws.get(api)
  const nodes = new MemberNodes(api.analysis.project, exported.checker, render, (from, member, symbol) => {
    api.member(from, member, symbol)
    draw?.data.set(member.id, structuredClone(member.data))
  })
  render.within(exported.declaration, () =>
    nodes.add(parent, exported.symbol, exported.declaration, description.declared, Boolean(exported.typeOnly)),
  )
}

function entriesReady(api: Api, lifecycle: RunLifecycle): boolean {
  if (lifecycle.inEntries) return false
  if (lifecycle.hasEntriesAhead && api.entries.length === 0) return false
  return lifecycle.completedEntries || api.entries.length > 0
}

function sameEntries(left: readonly Export['entry'][] | undefined, right: readonly Export['entry'][]): boolean {
  if (left?.length !== right.length) return false
  return left.every((entry, index) => entry === right[index])
}

function rethrowPublishError(publishError: unknown, stageError?: unknown): never {
  if (stageError !== undefined && publishError instanceof Error && publishError.cause === undefined) {
    const chained = new Error(publishError.message, {cause: stageError})
    chained.name = publishError.name
    ownFailures.add(chained)
    throw chained
  }
  if (typeof publishError === 'object' && publishError !== null) ownFailures.add(publishError)
  throw publishError
}

function serializeOutputs(context: ApiContext, api: Api): string {
  return JSON.stringify({
    graphEntities: context.graph.entities(),
    graphRelationships: context.graph.relationships(),
    contextEntries: context.entries().map(({steps: _steps, run: _run, ...entry}) => entry),
    metadata: context.metadata,
    apiEntities: api.entities(),
    apiRelationships: api.relationships(),
    apiListed: [...api.listed].map(entry => [entry.pkg.name, entry.subpath, entry.file]),
    apiExports: api.exports.map(item => [item.entry.subpath, item.entry.file, item.id, item.name, Boolean(item.typeOnly), item.reported]),
  })
}

function fallbackOutputCommitted(api: Api, lifecycle: RunLifecycle): boolean {
  if (lifecycle.fallbackOutputs === undefined) return false
  return serializeOutputs(lifecycle.context, api) !== lifecycle.fallbackOutputs
}

function syncPublishedEntries(api: Api, lifecycle: RunLifecycle, markOwnFailure: boolean, refreshingExports = false): void {
  if (lifecycle.publishError !== undefined && fallbackOutputCommitted(api, lifecycle)) {
    rethrowPublishError(lifecycle.publishError)
  }
  if (sameEntries(lifecycle.publishedEntries, api.entries)) return
  const draw = draws.get(api)
  const canRepublish =
    !hasRecordedDrawState(draw) && api.entities().length === 0 && (refreshingExports || (api.exports.length === 0 && api.listed.size === 0))
  if (canRepublish) {
    const next = readPublished(api, markOwnFailure)
    publishedViews.add(api)
    pendingStrip.delete(api)
    lifecycle.current = next
    lifecycle.mode = 'published'
    lifecycle.publishedEntries = [...api.entries]
    lifecycle.coveredEntries = new Set(api.entries)
    lifecycle.publishError = undefined
    lifecycle.failedEntries = undefined
    lifecycle.fallbackOutputs = undefined
    Object.assign(api, new Api(api.analysis), {entries: api.entries})
    return
  }
  const covered = lifecycle.coveredEntries
  if (covered !== undefined && api.entries.every(entry => covered.has(entry))) {
    lifecycle.publishedEntries = [...api.entries]
    return
  }
  const next = readPublished(api, markOwnFailure)
  // Keep the current program when it already holds every entry source so existing export checkers match it.
  const missingInCurrent = api.entries.some(
    entry => !lifecycle.current.project.sources.some(item => native(item.source.fileName) === entry.file),
  )
  if (missingInCurrent) lifecycle.current = next
  lifecycle.publishedEntries = [...api.entries]
  lifecycle.coveredEntries = new Set([...(covered ?? []), ...api.entries])
}

// Switch programs on demand, once entry discovery and filtering finish and before
// the first operation that consumes program bindings or exports.
function demandPublish(api: Api, refreshingExports = false): void {
  const lifecycle = lifecycles.get(api)
  if (!lifecycle) return
  if (lifecycle.mode === 'published') {
    syncPublishedEntries(api, lifecycle, true, refreshingExports)
    return
  }
  if (lifecycle.mode !== 'await-demand' || !entriesReady(api, lifecycle)) return
  publishView(api, true)
}

function demandPublishFromGetter(api: Api): void {
  const lifecycle = lifecycles.get(api)
  if (!lifecycle || lifecycle.beforeExports) return
  if (lifecycle.mode === 'published') {
    syncPublishedEntries(api, lifecycle, true)
    return
  }
  if (lifecycle.mode !== 'await-demand' || !entriesReady(api, lifecycle)) return
  if (lifecycle.inDrawSlot) {
    publishView(api, true)
    return
  }
  if (lifecycle.publishError !== undefined && sameEntries(lifecycle.failedEntries, api.entries)) return
  try {
    publishView(api, false)
  } catch (error) {
    lifecycle.publishError ??= error
    lifecycle.failedEntries ??= [...api.entries]
    lifecycle.fallbackOutputs ??= serializeOutputs(lifecycle.context, api)
  }
}

function hasRecordedDrawState(draw: SourceDraw | undefined): boolean {
  if (!draw) return false
  if ((draw.exports?.length ?? 0) > 0 || draw.refreshPrint !== undefined || draw.conflict !== undefined) return true
  return draw.steps.some(
    step =>
      step.kind === 'declare' ||
      step.kind === 'drawMembers' ||
      step.kind === 'remove' ||
      (step.kind === 'declarations' && step.items.length > 0),
  )
}

function readPublished(api: Api, markOwnFailure: boolean): Analysis {
  try {
    return published(baseAnalysis(api), api.entries)
  } catch (error) {
    if (markOwnFailure && typeof error === 'object' && error !== null) ownFailures.add(error)
    throw error
  }
}

// Install the published declaration view onto `api`: directly when no source exports
// or draws exist yet, or via ordered replay when source operations were recorded.
function publishView(api: Api, markOwnFailure: boolean): void {
  const lifecycle = lifecycles.get(api)
  if (lifecycle?.publishError !== undefined && fallbackOutputCommitted(api, lifecycle)) {
    rethrowPublishError(lifecycle.publishError)
  }
  if (publishedViews.has(api) || !requiresPublication(api)) {
    if (lifecycle) lifecycle.mode = 'published'
    return
  }
  const draw = draws.get(api)
  const populated = hasRecordedDrawState(draw) || api.entities().length > 0 || api.exports.length > 0 || api.listed.size > 0
  if (populated) {
    publishDraws(api, markOwnFailure)
    return
  }
  if (draw) {
    Reflect.deleteProperty(api, 'remove')
    draws.delete(api)
  }
  const next = readPublished(api, markOwnFailure)
  publishedViews.add(api)
  pendingStrip.delete(api)
  if (lifecycle) {
    lifecycle.current = next
    lifecycle.mode = 'published'
    lifecycle.publishedEntries = [...api.entries]
    lifecycle.coveredEntries = new Set(api.entries)
    lifecycle.publishError = undefined
    lifecycle.failedEntries = undefined
    lifecycle.fallbackOutputs = undefined
    Object.assign(api, new Api(api.analysis), {entries: api.entries})
    return
  }
  if (next !== api.analysis) Object.assign(api, new Api(next), {entries: api.entries})
}

function inventory(items: Export[]) {
  const byEntry = new Map<Export['entry'], Map<string, Export>>()
  for (const item of items) {
    const names = byEntry.get(item.entry) ?? new Map<string, Export>()
    names.set(item.name, item)
    byEntry.set(item.entry, names)
  }
  return (item: Export) => byEntry.get(item.entry)?.get(item.name)
}

// Replay built-in operations recorded on source onto the declaration-backed program,
// never user callbacks. A queue mutation affects later passes; only remove() can retract a completed draw.
function publishDraws(api: Api, markOwnFailure: boolean): void {
  const draw: SourceDraw = draws.get(api) ?? {steps: [], data: new Map(), originals: new Set<string>()}
  const lifecycle = lifecycles.get(api)
  const next = readPublished(api, markOwnFailure)
  const fresh = new Api(next)
  fresh.entries = api.entries
  publishedViews.add(fresh)
  const kept = new Map(api.entities().map(entity => [entity.id, entity]))
  const emitted = exportsOf(fresh)
  if (!draw.exports) {
    fresh.listed.clear()
    for (const entry of api.listed) fresh.listed.add(entry)
  }
  const publishedItem = inventory(emitted)
  const listed = draw.exports && inventory(draw.exports)
  const introduced = listed ? emitted.filter(item => !listed(item)) : []
  function remaining(queue: Export[]): Export[] {
    // Wildcard reporters depend on the pass's order, not the entry inventory.
    const selected = queue.map(publishedItem).filter(item => item !== undefined)
    return reporting([...selected, ...introduced])
  }
  fresh.exports = remaining(api.exports)
  const retained = inventory(fresh.exports)
  const groups = new Map<Map<string, string>, Map<string, string>>()
  const refreshed = new Map<Export[], ReturnType<typeof inventory>>()
  // Removed declarations still participate in condition conflicts, but
  // rendering them must not attribute unresolved types to the retained API.
  const withdrawn = new Api(fresh.analysis)
  withdrawn.entries = fresh.entries
  withdrawn.exported = fresh.exported
  withdrawn.qualified = fresh.qualified
  publishedViews.add(withdrawn)
  const originals = draw.originals
  const steps = draw.steps
  const lastRemoval = new Map<string, number>()
  for (const [index, step] of steps.entries()) {
    if (step.kind === 'remove') lastRemoval.set(step.id, index)
  }
  function replay(item: Export, surfaces: Map<string, string>, stepIndex: number) {
    const removedLater = (lastRemoval.get(item.id) ?? -1) > stepIndex
    const removed = removedLater || (originals.has(item.id) && !kept.has(item.id)) || (!item.reported && !retained(item))
    const target = removed ? withdrawn : fresh
    drawExport(target, item, surfaces)
  }
  // A wrapper can observe source reporters that disappear. Replay only recorded
  // operations; neither a name nor a read tells us what the hook would select.
  for (const [stepIndex, step] of steps.entries()) {
    if (step.kind === 'declarations') {
      const surfaces = new Map<string, string>()
      for (const item of remaining(step.items)) {
        replay(item, surfaces, stepIndex)
      }
    } else if (step.kind === 'declare') {
      // Register even an empty group so stripping its last export clears the source surface.
      const surfaces = groups.get(step.group) ?? new Map<string, string>()
      groups.set(step.group, surfaces)
      const item = publishedItem(step.item)
      if (!item) continue
      let reported = step.item.reported
      if (step.queue) {
        const lookup = refreshed.get(step.queue) ?? inventory(remaining(step.queue))
        refreshed.set(step.queue, lookup)
        reported = lookup(item)?.reported ?? reported
      }
      replay({...item, reported}, surfaces, stepIndex)
    } else if (step.kind === 'members') {
      for (const item of fresh.declarations()) {
        if (item.description.structured) drawMembersOf(fresh, item.entity.id)
      }
    } else if (step.kind === 'drawMembers') {
      if (fresh.has(step.parent)) drawMembersOf(fresh, step.parent)
    } else {
      fresh.remove(step.id)
      withdrawn.remove(step.id)
    }
  }
  for (const [callerGroup, publishedSurfaces] of groups) {
    callerGroup.clear()
    for (const [entityId, surface] of publishedSurfaces) callerGroup.set(entityId, surface)
  }
  const updated = new Map(fresh.entities().map(entity => [entity.id, entity]))
  for (const [entityId, original] of draw.data) {
    const previous = kept.get(entityId)
    if (!previous) fresh.remove(entityId)
    else annotations(original, previous.data, updated.get(entityId)?.data)
  }
  Reflect.deleteProperty(api, 'remove')
  if (lifecycle) {
    lifecycle.current = next
    lifecycle.mode = 'published'
    lifecycle.publishedEntries = [...api.entries]
    lifecycle.coveredEntries = new Set(api.entries)
    lifecycle.publishError = undefined
    lifecycle.failedEntries = undefined
    lifecycle.fallbackOutputs = undefined
    Object.assign(api, fresh, {analysis: api.analysis})
  } else {
    Object.assign(api, fresh)
  }
  draws.delete(api)
  publishedViews.add(api)
  pendingStrip.delete(api)
  draw.refreshPrint?.()
}

function stripPublishedSurface(api: Api): void {
  withoutStrippedExports(api)
  for (const declaration of api.declarations()) {
    withoutInternal(api, declaration)
    withoutInternalEnumMembers(api, declaration)
  }
  for (const member of api.members()) {
    if (strippedMember(api, member)) api.remove(member.entity.id)
  }
}

/**
 * The strip-internal stage (`TYPESCRIPT_PUBLIC_API.STRIP_INTERNAL`): under a tsconfig that sets `stripInternal`, each
 * export and drawn member the compiler leaves out of its declaration files is left out (`strippedInternal`,
 * `strippedExport`, `strippedMember`), an export with its members, and a kept export's facts are those its declaration
 * file gives (`withoutInternal`, `withoutInternalEnumMembers`): a class's nominal brands, a namespace of types' exports,
 * an enum's members.
 */
export function stripInternal(): ApiStage {
  return own(TYPESCRIPT_PUBLIC_API.STRIP_INTERNAL, context => {
    const api = context.analysis
    const lifecycle = lifecycles.get(api)
    if (lifecycle && lifecycle.hasEntriesAhead && api.entries.length === 0) {
      lifecycle.mode = 'await-demand'
      lifecycle.deferredStrip = true
      return
    }
    if (lifecycle) {
      if (lifecycle.mode === 'source-only') lifecycle.mode = 'await-demand'
      lifecycle.deferredStrip = true
    }
    try {
      if (lifecycle?.mode === 'published') syncPublishedEntries(api, lifecycle, true)
      publishView(api, true)
      stripPublishedSurface(api)
    } catch (error) {
      if (lifecycle) lifecycle.stripError = error
      throw error
    }
    if (lifecycle) {
      lifecycle.deferredStrip = false
      lifecycle.stripError = undefined
    }
  })
}

/**
 * Leave out the exports the compiler strips, and draw each declaration one of them reported under the export that
 * reports it now: a public wildcard subpath's, say, in place of an `@internal` re-export's at the root. An export a
 * stage before this one left out stays out.
 */
function withoutStrippedExports(api: Api): void {
  const stripped = new Set(api.exports.filter(item => strippedInternal(api, item.checker, item.symbol) || strippedExport(api, item)))
  if (!stripped.size) return
  // An ID a kept variant shares (a format condition's) is drawn again from it.
  const removed = new Set([...stripped].map(item => item.id).filter(drawn => api.has(drawn)))
  for (const drawn of removed) api.remove(drawn)
  const kept = api.exports.filter(item => !stripped.has(item))
  api.exports = reporting(kept)
  const surfaces = new Map<string, string>()
  for (const item of newReporters(api, kept, removed)) {
    declare(api, item, surfaces)
    if (api.declaration(item.id)?.description.structured) drawMembers(api, item.id)
  }
}

/**
 * typescript-public-api's default composition, made of its stages' factories. No option changes its stages: the options
 * (the configurations and entry points to read) are the analysis's, and `options` keeps the shape a composition takes.
 */
export function defaults(_options: Options = {}): Pipeline<Api> {
  return new Pipeline([entries(), exportsStage(), declarations(), members(), stripInternal()])
}

/** A failure of an extension's stage, which names the stage and keeps what it threw as its cause. */
class StageFailure extends Error {
  constructor(name: string, cause: unknown) {
    super(`Stage ${JSON.stringify(name)} failed`, {cause})
    this.name = 'StageFailure'
  }
}

/**
 * Run each stage in order. A failure of the built-in's own stages is the extraction's failure as it is; another stage's,
 * even one named as the built-in's it replaces, names the stage.
 */
async function runStages(context: ApiContext, pipeline: Pipeline<Api>): Promise<void> {
  const k = TYPESCRIPT_PUBLIC_API
  // replace retains the slot; removing and reinserting a renamed built-in retains only its implementation.
  const stages = pipeline.stages.map(stage => ({stage, slot: slotOf(stage), builtin: builtIns.get(implementationOf(stage.run))}))
  const inPhase = (name: StageName) => (step: (typeof stages)[number]) => step.slot === name || step.builtin === name
  const isEntries = inPhase(k.ENTRIES)
  const isExports = inPhase(k.EXPORTS)
  const isDeclarations = inPhase(k.DECLARATIONS)
  const isMembers = inPhase(k.MEMBERS)
  // An extra built-in must not displace a replacement in the original slot.
  const drawSlot = (name: StageName) => {
    const assigned = stages.findIndex(({slot}) => slot === name)
    return assigned >= 0 ? assigned : stages.findIndex(({builtin}) => builtin === name)
  }
  // Once a built-in draw pass runs, a replaced draw slot after it can forward strip.
  const drawPass = (name: StageName) => {
    const executed = stages.findLastIndex(({builtin}) => builtin === name)
    return executed >= 0 ? executed : stages.findLastIndex(({slot}) => slot === name)
  }
  const firstStrip = stages.findIndex(({builtin}) => builtin === k.STRIP_INTERNAL)
  const lastStrip = stages.findLastIndex(({builtin}) => builtin === k.STRIP_INTERNAL)
  const declarationsSlot = drawSlot(k.DECLARATIONS)
  const membersSlot = drawSlot(k.MEMBERS)
  const membersPass = drawPass(k.MEMBERS)
  const hasMembers = membersSlot >= 0
  const hasDeclarations = declarationsSlot >= 0
  const standardDeclarations = stages[declarationsSlot]?.builtin === k.DECLARATIONS
  const lastDeclarations = stages.findLastIndex(isDeclarations)
  const stripSlot = stages.findLastIndex(({slot}) => slot === k.STRIP_INTERNAL)
  // Preserve the source view for a hook that only annotates or removes
  // completed draws. A custom export, declaration or member pass instead
  // receives the declaration checker on first demand once entries are ready.
  const firstExports = stages.findIndex(isExports)
  let onlyAfterDraws = false
  if (firstStrip >= 0) {
    const hooks = stages.slice(0, firstStrip)
    const hookFirstExports = hooks.findIndex(isExports)
    const lastExports = hooks.findLastIndex(isExports)
    const hookDeclarations = hooks.findLastIndex(isDeclarations)
    onlyAfterDraws =
      hookFirstExports >= 0 &&
      lastExports < hookDeclarations &&
      hooks.some((step, index) => index > hookDeclarations && isMembers(step)) &&
      hooks.some(({builtin}, index) => index > hookDeclarations && builtin === undefined) &&
      hooks.every(
        (step, index) =>
          step.builtin !== undefined ||
          (!isExports(step) && !isDeclarations(step) && !isMembers(step) && (index < hookFirstExports || index > hookDeclarations)),
      )
  }
  const api = context.analysis
  let lifecycle: RunLifecycle | undefined
  if (api.analysis.project.programs.some(needsPublication)) {
    const raw = api.analysis
    const initialMode = firstStrip >= 0 && !onlyAfterDraws ? 'await-demand' : 'source-only'
    const active: RunLifecycle = {
      context,
      raw,
      current: raw,
      mode: initialMode,
      inEntries: false,
      hasEntriesAhead: stages.some(isEntries),
      completedEntries: false,
      beforeExports: false,
      inDrawSlot: false,
      deferredStrip: false,
    }
    lifecycle = active
    lifecycles.set(api, active)
    const projectView: Analysis['project'] = {
      ...raw.project,
      get programs() {
        demandPublishFromGetter(api)
        return active.current.project.programs
      },
      get sources() {
        demandPublishFromGetter(api)
        return active.current.project.sources
      },
      get errors() {
        return active.current.project.errors
      },
    }
    Object.assign(api, {analysis: {...raw, project: projectView}})
  }
  // A callback following the completed draw phases may forward strip when its original slot was removed.
  const afterDrawSlot = (name: StageName, index: number) => {
    const builtinSlot = stages.findLastIndex(step => step.slot === name && step.builtin === name)
    if (builtinSlot >= 0) return index > builtinSlot
    const replacedSlot = stages.findLastIndex(step => step.slot === name)
    if (replacedSlot < 0) return true
    const priorPass = stages.some((step, i) => i < replacedSlot && step.builtin === name)
    return index > replacedSlot || (priorPass && index === replacedSlot)
  }
  const canForwardStrip = (index: number) =>
    stages[index]?.builtin === undefined &&
    afterDrawSlot(k.ENTRIES, index) &&
    afterDrawSlot(k.DECLARATIONS, index) &&
    afterDrawSlot(k.MEMBERS, index)
  let deadline = lastStrip
  if (deadline < 0) deadline = stripSlot
  if (deadline < 0) deadline = stages.findLastIndex((_, index) => canForwardStrip(index))
  try {
    for (const [index, step] of stages.entries()) {
      const {stage, builtin} = step
      const entryStep = isEntries(step)
      if (lifecycle) {
        lifecycle.inEntries = entryStep
        lifecycle.hasEntriesAhead = stages.some((later, laterIndex) => laterIndex > index && isEntries(later))
        lifecycle.beforeExports = firstExports >= 0 && index < firstExports
        lifecycle.inDrawSlot = isDeclarations(step) || isMembers(step)
      }
      if (index <= deadline && !publishedViews.has(api)) pendingStrip.add(api)
      else pendingStrip.delete(api)
      const extension = builtin === undefined
      // A replacement may split selection and drawing over multiple callbacks.
      const declarationSelector = standardDeclarations
        ? index <= lastDeclarations
        : index !== stripSlot && (!hasDeclarations || !hasMembers || index < membersPass)
      if (extension && declarationSelector) api.exports = reporting(api.exports)
      try {
        await stage.run(context)
      } catch (error) {
        if (lifecycle?.stripError !== undefined) {
          if (error === lifecycle.stripError) throw error
          rethrowPublishError(lifecycle.stripError, error)
        }
        if (
          lifecycle?.publishError !== undefined &&
          (fallbackOutputCommitted(api, lifecycle) || sameEntries(lifecycle.failedEntries, api.entries))
        ) {
          rethrowPublishError(lifecycle.publishError, error)
        }
        if (typeof error === 'object' && error !== null && ownFailures.has(error)) throw error
        const conflict = draws.get(api)?.conflict
        // A scheduled built-in can still reconcile the source surfaces. A failing
        // hook before it is not evidence of conflicting published declarations.
        if (conflict && lastStrip < index) {
          throw new Error(`${conflict.message}; stage ${JSON.stringify(stage.name)} failed before publication`, {cause: error})
        }
        throw new StageFailure(stage.name, error)
      }
      if (lifecycle) {
        lifecycle.inEntries = false
        if (entryStep) lifecycle.completedEntries = true
        lifecycle.beforeExports = false
        lifecycle.inDrawSlot = false
        if (lifecycle.stripError !== undefined) {
          rethrowPublishError(lifecycle.stripError)
        }
        if (lifecycle.publishError !== undefined) {
          if (fallbackOutputCommitted(api, lifecycle) || sameEntries(lifecycle.failedEntries, api.entries)) {
            rethrowPublishError(lifecycle.publishError)
          }
          lifecycle.publishError = undefined
          lifecycle.failedEntries = undefined
          lifecycle.fallbackOutputs = undefined
        }
      }
      if (index === deadline) {
        pendingStrip.delete(api)
        const conflict = draws.get(api)?.conflict
        if (conflict) throw conflict
      }
    }
    if (lifecycle) {
      if (lifecycle.mode === 'await-demand') publishView(api, true)
      else if (lifecycle.mode === 'published') syncPublishedEntries(api, lifecycle, true)
      if (lifecycle.deferredStrip) {
        lifecycle.deferredStrip = false
        publishView(api, true)
        stripPublishedSurface(api)
      }
    }
  } finally {
    pendingStrip.delete(api)
    lifecycles.delete(api)
    if (lifecycle) Object.assign(api, {analysis: lifecycle.current})
  }
  context.finish()
}

/**
 * What the compiler reported explains most failures of the built-in's stages to find the API: such a failure is
 * reported as the analysis failure it is, with why the API couldn't be found ahead of its explanation. An extension's
 * stage fails as it threw.
 */
function failed(analysis: Analysis, error: unknown): unknown {
  const {project, scoped} = analysis
  if (!project.errors.length || !(error instanceof Error) || error instanceof StageFailure) return error
  const failure = analysisFailure(project, project.errors, scoped)
  return new ExtractorError(failure.summary, failure.first, `${error.message}\n${failure.message}`, {cause: error})
}

/**
 * The extraction of what the stages drew, judged against the programs' errors: one in a file that declares the API, a
 * type it names or an entry point, a configuration or global error, or an unresolved type in it, fails the extraction,
 * since its types may be wrong; any other error is recorded as a limitation, as it doesn't reach them.
 */
function judged(api: Api, context: ApiContext): Warned<Extraction> {
  const {project, scoped} = api.analysis
  const drawn = api.entities()
  const entities = sort([...drawn, ...context.graph.entities()])
  const relationships = sort([...api.relationships(), ...context.graph.relationships()])
  const relative = (file: string): string => slash(path.relative(project.root, native(file)))
  // An entry point whose every export a stage left out declares none of the API.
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
  // A type the compiler accepts unresolved, as an optional dependency's, is extracted by name, with what that misses.
  const ignored = api.ignored()
  if (ignored.length) {
    limitations.push(ignoredTypes(project.root, ignored))
    warnings.push(ignoredWarning(project.root, ignored))
  }
  if (project.errors.length) {
    // The run's log has TypeScript's messages; what may be shared names only where each error is and its code.
    process.stderr.write(`Warning: ${toleratedErrorsText(project.root, project.errors)}\n`)
    limitations.push(toleratedErrors(project.root, project.errors))
    warnings.push(toleratedWarning(project.root, project.errors))
  }
  // A stage's own limitations are added to the built-in's, never in place of them.
  const added = context.metadata.limitations
  const metadata: Record<string, Json> = {
    ecosystem: ECOSYSTEM,
    analysis: 'TypeScript checker public exports; implementation bodies and private members excluded',
    ...context.metadata,
    limitations: [...limitations, ...[added ?? []].flat()],
  }
  const result = extraction(SCHEMA, entities, relationships, metadata)
  return warnings.length ? {...result, warnings} : result
}

/** Build a composition over one analysis: the extraction, with the errors it tolerates as warnings beside it. */
export function build(analysis: Analysis, pipeline: Pipeline<Api>): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    selectTypeScript(analysis.compiler)
    return runNow(analysis, pipeline)
  })
}

async function runNow(analysis: Analysis, pipeline: Pipeline<Api>): Promise<Warned<Extraction>> {
  let api: Api
  let context: ApiContext
  try {
    api = new Api(analysis)
    context = new Context<Api>(api, RESERVED)
    await runStages(context, pipeline)
  } catch (error) {
    throw failed(analysis, error)
  }
  return judged(api, context)
}

/** An extraction without declarations: a revision without the API's sources, or a tsconfig read alone that holds none. */
export function emptyExtraction(): Extraction {
  return extraction(SCHEMA, [], [], {ecosystem: ECOSYSTEM})
}

/**
 * Analyze and run: the definition's inputs are read once (`options`), and `compose` gets them and returns the
 * composition, the default one unless given.
 * A grouped definition's tsconfig read alone (`context.only`) says which packages it read.
 */
export function extract(context: ExtractorContext, compose: (options: Options) => Pipeline<Api> = defaults): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    const given = options(context.input.projection.definition)
    let analysis: Analysis
    try {
      analysis = await analyzeNow(context, given)
    } catch (error) {
      // A tsconfig of a group read alone that holds none of its API adds nothing to it.
      if (error instanceof AddsNothingAlone) return emptyExtraction()
      throw error
    }
    const result = await runNow(analysis, compose(given))
    if (context.only === undefined) return result
    // Read alone, it says which packages it read, so the native CLI can hold the group to one directory per name.
    const packages = analysis.project.packages.filter(foundPackage).map(({name, directory}) => ({name, directory}))
    return {...result, metadata: {...result.metadata, packages}}
  })
}
