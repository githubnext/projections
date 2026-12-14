import {existsSync} from 'node:fs'
import path from 'node:path'
import type {Json} from '../types.js'
import type {ExtractorContext} from '../shared.js'

/** The oldest `@nestjs/core` with preview mode and the serialized graph. */
export const MINIMUM_NEST: [number, number] = [9, 3]
/** Nest's provider scopes, by the number its wrappers hold. */
export const SCOPES = ['DEFAULT', 'TRANSIENT', 'REQUEST'] as const
export const sourceFile = /\.(?:ts|tsx|mts|cts)$/u

/** What Nest provides a value under: a class, a string or a symbol. */
export type Token = unknown
/** Nest's instance wrapper: one provider or controller of one module, as its container holds it. */
export interface Wrapper {
  /** Nest's ID for it, which it makes up on every boot. */
  id: string
  name?: string
  token: Token
  /** Its class (`useClass`, or a class provider), or its factory (`useFactory`). */
  metatype?: ((...args: unknown[]) => unknown) | null
  /** A factory's dependencies (`inject`). */
  inject?: unknown[] | null
  /** A value provider's value (`useValue`); preview mode instantiates nothing else. */
  instance?: unknown
  /** Its scope, an index into {@link SCOPES}. */
  scope?: number
  durable?: boolean
  /** Whether it forwards to another token (`useExisting`). */
  isAlias?: boolean
  isDependencyTreeStatic: () => boolean
}
/** A module of Nest's container: one configuration of a module class. */
export interface NestModule {
  /** Nest's ID for it, which it makes up on every boot. */
  id: string
  name: string
  /** The module class. */
  metatype: unknown
  isGlobal?: boolean
  providers: Map<Token, Wrapper>
  controllers: Map<Token, Wrapper>
  /** The modules it imports: those it declares, and every global module. */
  imports: Set<NestModule>
  exports: Set<Token>
}
interface GraphEdge {
  source: string
  target: string
  metadata: {type: string; injectionType?: string; keyOrIndex?: string | number | symbol}
}
/** Nest's serialized graph, the data Nest Devtools reads: the injections it resolved, by edge. */
export interface Graph {
  status?: string
  edges: Record<string, GraphEdge>
  metadata?: unknown
}
export interface SerializedGraph {
  toJSON: () => Graph
}
/** What a provider requests: a constructor parameter, a property or a factory's dependency. */
export interface Dependency {
  injection: 'constructor' | 'property' | 'factory'
  keyOrIndex: string | number
  token: Token
  /** Which request for its token this is among its provider's parameters, from 1 (see `occurrences`). */
  occurrence: number
  optional: boolean
  parameter?: string
}
/** A provider or controller of one module, with the IDs nestjs-di gives it. */
export interface Registration {
  module: NestModule
  /** Its module's key, as `moduleKeys` gives it. */
  moduleKey: string
  wrapper: Wrapper
  role: 'provider' | 'controller'
  /** Its service's ID: `service:<module>:<token>`. */
  service: string
  /** Its registration's ID: under its service's. */
  registration: string
  /** Whether it is the application's own: registered by an application module, and not Nest's. */
  application: boolean
}

export const slash = (value: string): string => value.split(path.sep).join('/')
export const within = (root: string, file: string): boolean => {
  const relative = path.relative(root, file)
  return relative === '' || (relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative))
}
export const describe = (error: unknown): string => (error instanceof Error ? error.message : String(error))
/**
 * The metadata a decorator set on `target` under `key` (`Reflect.getMetadata`), as the application's own
 * `reflect-metadata` holds it.
 */
export const getMetadata = (key: string, target: unknown): unknown =>
  (Reflect as unknown as {getMetadata?: (key: string, target: unknown) => unknown}).getMetadata?.(key, target)

function inputs(context: ExtractorContext): Record<string, Json> {
  return context.input.projection.definition.inputs ?? {}
}

/** A string input, if the definition sets it: a nonempty string, or an error naming it. */
export function optionalString(context: ExtractorContext, key: string): string | undefined {
  const value = inputs(context)[key]
  if (value === undefined) return undefined
  if (typeof value !== 'string' || !value.trim()) throw new Error(`inputs.${key} must be a nonempty string`)
  return value
}

export function nearest(root: string, start: string, name: string): string | undefined {
  for (let directory = start; within(root, directory); directory = path.dirname(directory)) {
    if (existsSync(path.join(directory, name))) return path.join(directory, name)
    if (directory === root) break
  }
  return undefined
}
