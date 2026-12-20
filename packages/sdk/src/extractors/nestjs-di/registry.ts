import {
  className,
  declaredDependencies,
  declaredImportsOf,
  moduleName,
  SCOPES,
  type Dependency,
  type Evidence,
  type Json,
  type Link,
  type NestModule,
  type Registration,
  type Wrapper,
} from '@githubnext/projections-typescript-support/nestjs'
import type {Context, Relationship} from '../../extractor/pipeline.ts'
import type {Analysis} from './analysis.ts'

/** The context nestjs-di's stages share. */
export type NestContext = Context<Analysis>

/**
 * The ID prefixes nestjs-di's items use; an extension's own items use others. Registrations are under their service,
 * and relationships under what they start from.
 */
export const RESERVED = ['module', 'service', 'implementation'] as const

/** What nestjs-di draws, by kind. */
export const ENTITY = {
  module: 'module',
  service: 'service',
  registration: 'registration',
  implementation: 'implementation',
} as const
/** How nestjs-di relates what it draws, by kind. */
export const RELATIONSHIP = {
  imports: 'imports',
  registration: 'registration',
  provides: 'provides',
  implements: 'implements',
  dependsOn: 'dependsOn',
  aliases: 'aliases',
} as const

/** A provider's lifetime, as the dependency-injection vocabulary names it. */
export type LifetimeName = 'transient' | 'scoped' | 'singleton'

/** A registration's lifetime: as Nest's scope declares it, and as its dependency tree makes it. */
export interface Lifetime {
  /** Nest's scope: `DEFAULT`, `TRANSIENT` or `REQUEST`. */
  readonly scope: string
  /** The lifetime the scope declares. */
  readonly declared: LifetimeName
  /** The lifetime it has: a singleton that injects a request-scoped provider is re-created per request. */
  readonly lifetime: LifetimeName
}

/** How a registration provides its token. */
export type RegistrationKind = 'alias' | 'factory' | 'class' | 'value'

/** What a registration provides: its class, its factory or its value's class. */
export interface Implementation {
  readonly id: string
  readonly label: string
  readonly data: {readonly type: string} | {readonly factory: string}
  /** The class its evidence is read from, when it has one. */
  readonly source?: unknown
}

/** The lifetime each of Nest's scopes declares. */
const DECLARED: Readonly<Record<string, LifetimeName>> = {TRANSIENT: 'transient', REQUEST: 'scoped'}

/** A registration's lifetime, as Nest's scope and whether its dependency tree is static decide it. */
export function lifetimeOf(wrapper: Wrapper): Lifetime {
  const scope = SCOPES[wrapper.scope ?? 0] ?? 'DEFAULT'
  const declared = DECLARED[scope] ?? 'singleton'
  // A provider that injects a request-scoped one is itself re-created per request.
  const lifetime = declared === 'singleton' && !wrapper.isDependencyTreeStatic() ? 'scoped' : declared
  return {scope, declared, lifetime}
}

/** How a registration provides its token: an alias (`useExisting`), a factory, a class or a value. */
export function registrationKind(wrapper: Wrapper): RegistrationKind {
  if (wrapper.isAlias) return 'alias'
  if (wrapper.inject) return 'factory'
  if (wrapper.metatype) return 'class'
  return 'value'
}

/** JavaScript's built-in container classes, which never name a value's implementation. */
const CONTAINERS: ReadonlySet<unknown> = new Set([Object, Array, Map, Set, Function, Promise])

/** The class of a value provider's value (a primitive's wrapper class too), unless it is a built-in container class. */
function valueClass(wrapper: Wrapper): {name: string | undefined; constructor: unknown} {
  const instance = wrapper.instance
  const constructor: unknown = instance === null || instance === undefined ? undefined : Reflect.get(new Object(instance), 'constructor')
  const named = typeof constructor === 'function' && Boolean(constructor.name) && !CONTAINERS.has(constructor)
  return {name: named ? className(constructor) : undefined, constructor}
}

/** A factory's name, or `useFactory` for an anonymous one. */
const factoryName = (target: {name: string}): string => (target.name && target.name !== 'useFactory' ? target.name : 'useFactory')

/** What a registration provides: its class, its factory or its value's class; `undefined` for an alias or a bare value. */
export function implementationOf(analysis: Analysis, registration: Registration): Implementation | undefined {
  const {wrapper, moduleKey} = registration
  const target = wrapper.metatype
  const id = `${ENTITY.implementation}:${moduleKey}:${analysis.tokens.tokenId(wrapper.token)}`
  const kind = registrationKind(wrapper)
  if (kind === 'class' && typeof target === 'function') {
    const name = className(target)
    return {id, label: name, data: {type: name}, source: target}
  }
  if (kind === 'factory' && typeof target === 'function') {
    const name = factoryName(target)
    return {id, label: `${name}()`, data: {factory: name}}
  }
  if (kind !== 'value') return undefined
  const {name, constructor} = valueClass(wrapper)
  if (!name) return undefined
  return {id, label: name, data: {type: name}, source: constructor}
}

/** How a registration's data names what implements it: its class (`implementation`) or its factory (`factory`). */
function implementationField({data}: Implementation): Record<string, string> {
  return 'type' in data ? {implementation: data.type} : {factory: data.factory}
}

/** The evidence for an application class: the source file that defines it. */
export function evidenceOf(analysis: Analysis, value: unknown): {evidence: Evidence[]} | Record<string, never> {
  const file = analysis.origins.application.get(value)
  return file ? {evidence: [{kind: 'nestjs', source: file}]} : {}
}

/** Whether a module is the application's own: its class comes from a repository source. */
export const applicationModule = (analysis: Analysis, module: NestModule): boolean => analysis.origins.application.has(module.metatype)

/** A module's ID. */
export function moduleId(analysis: Analysis, module: NestModule): string {
  return `${ENTITY.module}:${analysis.moduleKeys.get(module)}`
}

/** Draw a module, and its declared imports of the modules the extraction keeps. Returns its ID. */
export function drawModule(context: NestContext, module: NestModule): string {
  const {analysis} = context
  const id = moduleId(analysis, module)
  const application = applicationModule(analysis, module)
  context.graph.entity({
    id,
    kind: ENTITY.module,
    label: moduleName(module),
    data: {
      global: module.isGlobal === true,
      origin: application ? 'application' : 'framework',
      root: module.name === analysis.rootModule && application,
    },
    ...evidenceOf(analysis, module.metatype),
  })
  // An import Nest couldn't resolve (a circular one without forwardRef) is undefined.
  for (const imported of module.imports as Set<NestModule | undefined>) {
    if (!imported || !analysis.kept.modules.has(imported) || imported === module) continue
    // Nest adds every global module to every module's imports; only declared imports are boundaries.
    if (imported.isGlobal && !declaredImportsOf(module).has(imported.metatype)) continue
    const to = moduleId(analysis, imported)
    context.graph.connect({
      id: `${id}:${RELATIONSHIP.imports}:${analysis.moduleKeys.get(imported)}`,
      kind: RELATIONSHIP.imports,
      from: id,
      to,
      data: {reexported: module.exports.has(imported.metatype)},
    })
  }
  return id
}

/** Draw a registration: its service, the registration and what implements it, each related to the next. */
export function register(context: NestContext, registration: Registration): void {
  const {analysis} = context
  const {wrapper, module, moduleKey} = registration
  const {tokenLabel, tokenId, tokenKind} = analysis.tokens
  const token = wrapper.token
  const exported = module.exports.has(token)
  context.graph.entity({
    id: registration.service,
    kind: ENTITY.service,
    label: tokenLabel(token),
    data: {token: tokenId(token), tokenKind: tokenKind(token), module: moduleKey, exported},
    ...(typeof token === 'function' ? evidenceOf(analysis, token) : {}),
  })
  const {scope, declared, lifetime} = lifetimeOf(wrapper)
  const data: Record<string, Json> = {
    lifetime,
    scope,
    ordinal: 0,
    registrationKind: registrationKind(wrapper),
    module: moduleKey,
    exported,
    role: registration.role,
    origin: registration.application ? 'application' : 'framework',
  }
  if (lifetime !== declared) data.declaredLifetime = declared
  if (wrapper.durable) data.durable = true
  const implementation = implementationOf(analysis, registration)
  if (implementation) Object.assign(data, implementationField(implementation))
  context.graph.entity({id: registration.registration, kind: ENTITY.registration, label: `${tokenLabel(token)} (${moduleKey})`, data})
  context.graph.connect({
    id: `${registration.registration}:binds`,
    kind: RELATIONSHIP.registration,
    from: registration.service,
    to: registration.registration,
  })
  context.graph.connect({
    id: `${ENTITY.module}:${moduleKey}:${RELATIONSHIP.provides}:${registration.registration}`,
    kind: RELATIONSHIP.provides,
    from: `${ENTITY.module}:${moduleKey}`,
    to: registration.registration,
  })
  if (!implementation) return
  context.graph.entity({
    id: implementation.id,
    kind: ENTITY.implementation,
    label: implementation.label,
    data: implementation.data,
    ...evidenceOf(analysis, implementation.source),
  })
  context.graph.connect({
    id: `${registration.registration}:${RELATIONSHIP.implements}`,
    kind: RELATIONSHIP.implements,
    from: registration.registration,
    to: implementation.id,
  })
}

/**
 * The relationship an injection draws: a registration's implementation depends on the service it requests, or an alias
 * (`useExisting`) aliases it. An implementation that isn't drawn (a value without a known class) depends on nothing.
 */
export function dependencyOf(analysis: Analysis, link: Link): Relationship | undefined {
  const dependency = link.dependency
  const requested = dependency ? analysis.tokens.tokenId(dependency.token) : undefined
  if (link.alias) {
    return {
      id: `${link.from.registration}:${RELATIONSHIP.aliases}`,
      kind: RELATIONSHIP.aliases,
      from: link.from.registration,
      to: link.to.service,
      confidence: link.confidence,
    }
  }
  const implementation = implementationOf(analysis, link.from)?.id
  if (!implementation) return undefined
  const injection = dependency?.injection ?? 'constructor'
  const data: Record<string, Json> = {injection, optional: dependency?.optional ?? false, collection: false}
  if (dependency?.parameter) data.parameter = dependency.parameter
  if (requested) data.token = requested
  const counted = dependency && requested ? {...dependency, occurrence: occurrence(analysis, link.from, dependency, requested)} : dependency
  return {
    id: `${implementation}:${RELATIONSHIP.dependsOn}:${injection}:${dependencyKey(counted, requested) ?? link.to.service}`,
    kind: RELATIONSHIP.dependsOn,
    from: implementation,
    to: link.to.service,
    ...(dependency?.parameter ? {label: dependency.parameter} : {}),
    data,
    confidence: link.confidence,
  }
}

/** Draw an injection's relationship (see {@link dependencyOf}), unless it draws none. */
export function depend(context: NestContext, link: Link): void {
  const relationship = dependencyOf(context.analysis, link)
  if (relationship) context.graph.connect(relationship)
}

/**
 * A parameter's occurrence among its provider's parameters whose requested tokens have its ID: as `occurrences`
 * counts them by token, except that tokens Nest made up which share an ID (two mixins declared as `Holder`, each
 * registered in its own module) count together, so neither dependency's edge replaces the other's.
 */
function occurrence(analysis: Analysis, from: Registration, dependency: Dependency, requested: string): number {
  const alike = declaredDependencies(from.wrapper).filter(
    item => item.injection !== 'property' && analysis.tokens.tokenId(item.token) === requested,
  )
  const index = alike.findIndex(item => item.keyOrIndex === dependency.keyOrIndex)
  return index === -1 ? dependency.occurrence : index + 1
}

/**
 * What identifies a dependency among its implementation's: a property's key, or a parameter's requested token and its
 * occurrence among the parameters requesting it (`#2` for the second), never its position (see `occurrences`). The
 * position is no part of the edge either: reordering parameters changes no dependency. A `#` (and `%`) in the token is
 * escaped, so the second `CACHE` (`string:CACHE#2`) and a token named `CACHE#2` (`string:CACHE%232`) never collide.
 */
function dependencyKey(dependency: Dependency | undefined, requested: string | undefined): string | undefined {
  if (!dependency) return undefined
  if (dependency.injection === 'property') return String(dependency.keyOrIndex)
  const token = (requested ?? String(dependency.keyOrIndex)).replaceAll('%', '%25').replaceAll('#', '%23')
  return dependency.occurrence > 1 ? `${token}#${dependency.occurrence}` : token
}
