import path from 'node:path'
import type ts from 'typescript'
import {
  child,
  classKey,
  enclosingName,
  evidence,
  id,
  slash,
  type LayerBinding,
  type Provision,
} from '@githubnext/projections-typescript-support/effect'
import type {Flow, Node} from '../../decomposition.ts'
import type {Analysis, Root, Tag} from './analysis.ts'

/** The flow effect-di's passes share. */
export type EffectFlow = Flow<Analysis>

/** The ID prefixes effect-di's items use; an extension's own items use others. Registrations are under their service. */
export const RESERVED = ['service', 'implementation'] as const

/** What effect-di draws, by kind. */
export const ENTITY = {service: 'service', implementation: 'implementation', registration: 'registration'} as const
/** How effect-di relates what it draws, by kind. */
export const RELATIONSHIP = {registration: 'registration', implements: 'implements', dependsOn: 'dependsOn'} as const

/** A service: what a tag stands for. */
export interface ServiceData {
  readonly type: string
  /** The tag's key, else the type's name. */
  readonly token: string
  readonly tokenKind: 'type' | 'effect-tag'
}

/** A Layer as one provision builds it. */
export interface ImplementationData {
  readonly factory: string
}

/** How long what a registration provides lives, and why. */
export interface Lifetime {
  readonly lifetime: 'transient' | 'scoped' | 'singleton'
  readonly scope: string
}

/** A service, registered where it is provided. */
export interface RegistrationData extends Lifetime {
  readonly module: string
  /** Which of the provision's registrations of the service, counted from 1. */
  readonly ordinal: number
  readonly registrationKind: 'factory'
  readonly implementation: string
  /** What ties the resource it acquires to a scope (`Layer.scoped`). */
  readonly resourceScope?: string
}

/** Where a provision is written: its module, the declaration it is in, and which of that declaration's provisions. */
type Site = readonly [module: string, name: string, index: string]

/** What one run has drawn so far, beside its graph. */
interface State {
  /** Provisions numbered so far, by module and enclosing declaration. */
  readonly sites: Map<string, number>
  /**
   * The keys of tags declared apart from their service type (`Context.GenericTag`), by that type's symbol, for a Layer
   * whose tag isn't visible. `undefined` when tags with different keys share the type, so the type alone can't tell.
   */
  readonly keys: Map<ts.Symbol, string | undefined>
}

const states = new WeakMap<EffectFlow, State>()

function state(flow: EffectFlow): State {
  let found = states.get(flow)
  if (!found) {
    found = {sites: new Map(), keys: new Map()}
    states.set(flow, found)
  }
  return found
}

/** A node's file, relative to the project. */
export function fileOf(flow: EffectFlow, node: ts.Node): string {
  return slash(path.relative(flow.analysis.project.root, node.getSourceFile().fileName))
}

/** The module a service type is declared in, an installed package's by its path inside the package. */
function origin(file: string): string {
  const installed = file.split('/node_modules/').at(-1) ?? file
  return installed.startsWith('../') || path.isAbsolute(installed) ? path.basename(installed) : installed
}

/**
 * The service a type stands for, drawn the first time: keyed by its tag's identifier where that resolves (`key`, when
 * the tag itself is known), else by the type and the module declaring it. Returns its ID.
 */
export function service(flow: EffectFlow, checker: ts.TypeChecker, type: ts.Type, site: ts.Node, key?: string): string {
  const symbol = type.aliasSymbol ?? type.getSymbol()
  const declaration = symbol?.declarations?.[0]
  const label = symbol?.getName() ?? checker.typeToString(type)
  const token = key ?? classKey(checker, type) ?? (symbol && state(flow).keys.get(symbol))
  const file = declaration ? fileOf(flow, declaration) : fileOf(flow, site)
  const external = file.startsWith('../') || path.isAbsolute(file) || file.split('/').includes('node_modules')
  const serviceId = token === undefined ? id(ENTITY.service, origin(file), label) : id(ENTITY.service, token)
  flow.graph.entity<ServiceData>({
    id: serviceId,
    kind: ENTITY.service,
    label,
    data: {type: label, token: token ?? label, tokenKind: token === undefined ? 'type' : 'effect-tag'},
    evidence: evidence(flow.analysis.project, external ? site : (declaration ?? site)),
  })
  return serviceId
}

/** The service a declared tag stands for, drawn the first time; a Layer whose tag isn't visible finds it by its type. */
export function declare(flow: EffectFlow, tag: Tag): string {
  const symbol = tag.service.aliasSymbol ?? tag.service.getSymbol()
  if (symbol && classKey(tag.checker, tag.service) === undefined) {
    const {keys} = state(flow)
    const shared = keys.has(symbol) && keys.get(symbol) !== tag.key
    keys.set(symbol, shared ? undefined : tag.key)
  }
  return service(flow, tag.checker, tag.service, tag.node, tag.key)
}

/**
 * A registration's lifetime, from where and how its Layer is provided. Effect builds a provision's Layers once per run
 * of the program it provides, sharing each in that build's memo map. So a Layer in a `Layer.fresh` memo map is built
 * apart from the rest of the provision (transient), one provided in a function that runs per call lives for that call
 * (scoped), and one provided once at startup is shared app-wide (singleton). A provision that builds its Layers locally
 * (Effect 4's `Effect.provide(…, {local: true})`) builds them apart from any its program already built, as `Layer.fresh`
 * does (transient). What the Layer acquires with a finalizer (`Layer.scoped`, or a `Layer.effect` whose effect requires
 * `Scope`) is recorded as its `resourceScope`, apart from this.
 */
export function lifetimeOf(binding: LayerBinding, runs: Provision, local: boolean): Lifetime {
  if (binding.boundary) return {lifetime: 'transient', scope: 'Layer.fresh'}
  if (local) return {lifetime: 'transient', scope: 'Effect.provide local'}
  if (runs === 'call') return {lifetime: 'scoped', scope: 'provided per call'}
  if (runs === 'deferred') return {lifetime: 'scoped', scope: 'memoized per run'}
  return {lifetime: 'singleton', scope: 'memoized Layer'}
}

/** A registration's label: where it is provided, numbered when that provision registers the service more than once. */
const registrationLabel = (name: string, ordinal: number): string => (ordinal > 1 ? `${name} #${ordinal}` : name)

/** Draw what a root builds: an implementation per Layer, a registration per service it provides, and its dependencies. */
export function register(flow: EffectFlow, root: Root): void {
  const module = fileOf(flow, root.node)
  const name = enclosingName(root.node)
  const {sites} = state(flow)
  const counted = `${module}\0${name}`
  const index = (sites.get(counted) ?? 0) + 1
  sites.set(counted, index)
  const site: Site = [module, name, String(index)]
  const built = new Set<string>()
  const ordinals = new Map<string, number>()
  const occurrences = new Map<string, number>()
  for (const binding of root.bindings) {
    // Effect builds a Layer once per memo map, however many times the composition reaches it.
    const memo = `${binding.boundary}\0${binding.identity}`
    if (built.has(memo)) continue
    built.add(memo)
    registerBinding(flow, root, site, binding, ordinals, occurrences)
  }
}

function registerBinding(
  flow: EffectFlow,
  root: Root,
  site: Site,
  binding: LayerBinding,
  ordinals: Map<string, number>,
  occurrences: Map<string, number>,
): void {
  const {checker, declaration, label, outputs, requirements, resource, key} = binding
  // Each provision builds its own instance of a Layer, so its implementation is per provision too.
  const written = `${fileOf(flow, declaration)}\0${label}`
  const occurrence = (occurrences.get(written) ?? 0) + 1
  occurrences.set(written, occurrence)
  const implementation = id(ENTITY.implementation, fileOf(flow, declaration), label, ...site, String(occurrence))
  flow.graph.entity<ImplementationData>({
    id: implementation,
    kind: ENTITY.implementation,
    label,
    data: {factory: label},
    evidence: evidence(flow.analysis.project, declaration),
  })
  const lifetime = lifetimeOf(binding, root.runs, root.local)
  const [module, name] = site
  for (const type of outputs) {
    // A constructor's tag provides its one output.
    const provided = service(flow, checker, type, root.node, outputs.length === 1 ? key : undefined)
    const ordinal = (ordinals.get(provided) ?? 0) + 1
    ordinals.set(provided, ordinal)
    // Where it is provided, not what implements it: swapping the implementation keeps the registration.
    const registration = child(provided, ENTITY.registration, ...site, String(ordinal))
    const node: Node<RegistrationData> = {
      id: registration,
      kind: ENTITY.registration,
      label: registrationLabel(name, ordinal),
      data: {
        ...lifetime,
        module,
        ordinal,
        registrationKind: 'factory',
        implementation: label,
        ...(resource ? {resourceScope: resource} : {}),
      },
      evidence: evidence(flow.analysis.project, root.node),
    }
    flow.graph.entity(node)
    link(flow, RELATIONSHIP.registration, provided, registration, `${registration}:binds`)
    link(flow, RELATIONSHIP.implements, registration, implementation, `${registration}:implements`)
  }
  const dependencies = new Set(requirements.map(type => service(flow, checker, type, root.node)))
  for (const dependency of dependencies) {
    link(flow, RELATIONSHIP.dependsOn, implementation, dependency, `${implementation}:dependsOn:${dependency}`)
  }
}

/** A relationship, its ID composed from IDs already encoded, so nothing in it is encoded twice. */
function link(flow: EffectFlow, kind: string, from: string, to: string, identifier: string): void {
  flow.graph.connect({id: identifier, kind, from, to, confidence: 'derived'})
}
