import Type, {type Static, type TProperties, type TSchema} from 'typebox'

/**
 * Where a shared schema is defined: a published document, its major version (absent for version 0), and the name of
 * its `$defs` entry (absent for the document's root). The generator emits every other use as a `$ref` to it. The marker is non-enumerable, so
 * it never appears in a schema's JSON, and TypeBox copies it with the schema (as `Type.Optional` does).
 */
export interface Home {
  document: string
  version?: number
  name?: string
}

const marker = '~projections'
const registry = new Map<string, TSchema>()
const key = (home: Home) => `${home.document}/v${home.version ?? 0}#${home.name ?? ''}`

/**
 * Marks `schema` as defined in `document` (at major `version`, default 0): as its root when `name` is undefined, else
 * as its `$defs` entry `name`.
 */
export function define<T extends TSchema>(document: string, name: string | undefined, schema: T, version = 0): T {
  const home: Home = {document, ...(version ? {version} : {}), ...(name === undefined ? {} : {name})}
  if (registry.has(key(home))) throw new Error(`${key(home)} is defined twice`)
  const existing = homeOf(schema)
  if (existing) throw new Error(`${key(home)} is already defined as ${key(existing)}`)
  registry.set(key(home), schema)
  Object.defineProperty(schema, marker, {value: home, enumerable: false})
  return schema
}

/** Where `schema` was defined with `define`, from its hidden marker; `undefined` for an inline schema or non-object. */
export function homeOf(schema: unknown): Home | undefined {
  return typeof schema === 'object' && schema !== null ? (schema as {[marker]?: Home})[marker] : undefined
}

/** The schema defined at `home`. */
export function definitionAt(home: Home): TSchema | undefined {
  return registry.get(key(home))
}

/** Every named definition in `document` at major `version` (default 0), in definition order. */
export function definitionsOf(document: string, version = 0): [string, TSchema][] {
  return [...registry].flatMap(([, schema]) => {
    // Every registered schema has a home: `define` registers it with one.
    const home = homeOf(schema)
    return home?.document === document && (home.version ?? 0) === version && home.name !== undefined
      ? [[home.name, schema] as [string, TSchema]]
      : []
  })
}

/** Whether `copy` has every own property of `of`, hidden ones included, so it is the same schema. */
const copies = <T extends object>(copy: object, of: T): copy is T => Reflect.ownKeys(of).every(name => Object.hasOwn(copy, name))

/** `schema` with `options` (such as a use-specific description), still emitted as a `$ref` to its home. */
export function annotated<T extends TSchema>(schema: T, options: {description?: string; since?: number; default?: unknown}): T {
  const copy = Object.defineProperties({}, Object.getOwnPropertyDescriptors(schema))
  if (!copies(copy, schema)) throw new Error('A copied schema lost a property')
  return Object.assign(copy, options)
}

/** An object that rejects unknown properties. */
export function Closed<P extends TProperties>(properties: P, options: object = {}) {
  return Type.Object(properties, {additionalProperties: false, ...options})
}

/** An object whose every property is `value`, as `additionalProperties` rather than a pattern. */
export function Dictionary<T extends TSchema>(value: T, options: object = {}) {
  return Type.Unsafe<Record<string, Static<T>>>({type: 'object', ...options, additionalProperties: value})
}

/** A string that isn't empty or only whitespace, as the engine requires. */
export function NonBlank(options: object = {}) {
  return Type.String({minLength: 1, pattern: '\\S', ...options})
}

export {maxTimeoutMs as MaxTimeoutMs} from '../constants.js'
