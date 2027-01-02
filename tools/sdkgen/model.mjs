// The intermediate model sdkgen's type emitters read: the published JSON Schemas (packages/schemas/schemas) as named
// records, enums, arrays, maps and scalars, with each schema's documentation. It maps only the subset every SDK can
// type and rejects anything else, naming it, so the schemas stay inside that subset. Keywords that only validate
// (lengths, patterns, bounds, `required`-only `anyOf`s, conditionals that constrain declared fields) don't change a
// type and are left to the validators.
import {readdirSync, readFileSync} from 'node:fs'
import {join} from 'node:path'
import {pascal as pascalWords} from './contract.mjs'
import {constrainsOnly, definedRecord, enumeration, merged, union} from './shapes.mjs'
import {dotnetFactsSchemas} from './selection.mjs'

export const schemaBase = 'https://schemas.projections.githubnext.com/'

/** Keywords that validate a value without changing its type. */
const validationOnly = new Set([
  '$comment',
  '$defs',
  '$id',
  '$schema',
  'contains',
  'default',
  'dependentRequired',
  'examples',
  'exclusiveMaximum',
  'exclusiveMinimum',
  'format',
  'maxContains',
  'maxItems',
  'maxLength',
  'maxProperties',
  'maximum',
  'minContains',
  'minItems',
  'minLength',
  'minProperties',
  'minimum',
  'multipleOf',
  'not',
  'pattern',
  'propertyNames',
  // A domain fact's fluency level (docs/contracts/fluency.md), an annotation.
  'since',
  // A fact kind's promise (docs/contracts/facts.md), which emitters read from the kind's schema themselves.
  'stability',
  'title',
  'uniqueItems',
])

/** Keywords a type is built from. */
const structural = new Set([
  '$ref',
  'additionalProperties',
  'allOf',
  'anyOf',
  'const',
  'description',
  'else',
  'enum',
  'if',
  'items',
  'properties',
  'required',
  'then',
  'type',
])

/** `at` (`extraction/v0.json#/$defs/entity`, or one already absolute) as an absolute location. */
function absolute(at) {
  const [document, pointer = ''] = at.split('#')
  if (/^[a-z][a-z0-9+.-]*:/u.test(document)) return at
  return `${schemaBase}${document}#${pointer}`
}

/** A `$ref` resolved against the location it appears at. */
function resolve(ref, location) {
  if (ref.startsWith('#')) return `${location.split('#')[0]}${ref}`
  return ref.includes('#') ? ref : `${ref}#`
}

/** Every published schema document, and the .NET extractors' private facts schemas, by its `$id`. */
export function loadSchemas(repository) {
  const documents = new Map()
  for (const root of ['packages/schemas/schemas', dotnetFactsSchemas].map(directory => join(repository, directory))) {
    for (const entry of readdirSync(root, {recursive: true, withFileTypes: true})) {
      if (!entry.isFile() || !entry.name.endsWith('.json')) continue
      const document = JSON.parse(readFileSync(join(entry.parentPath, entry.name), 'utf8'))
      documents.set(document.$id, document)
    }
  }
  return documents
}

/**
 * The model of the `named` locations (`{name, at: 'extraction/v0.json#/$defs/entity'}`): each a record or enum, with
 * every record they reach, and `opaque` locations (a definition) as JSON objects. A record reached that isn't named
 * is named after the field that holds it (`ExtractionTolerance`), and any construct outside the subset is an error.
 */
export class Model {
  constructor(schemas, {named = [], opaque = []} = {}) {
    this.schemas = schemas
    this.names = new Map(named.map(({name, at}) => [absolute(at), name]))
    /** Locations whose records a named record also holds: a domain's refinement that applies to every kind. */
    this.also = new Map(named.map(({at, also = []}) => [absolute(at), also.map(absolute)]))
    this.opaque = new Set(opaque.map(at => absolute(at)))
    /** Each named type, by name, in the order it was first reached. */
    this.types = new Map()
    for (const {at} of named) this.#named(absolute(at))
  }

  /** The schema at an absolute location. */
  node(location) {
    const [id, pointer = ''] = location.split('#')
    const document = this.schemas.get(id)
    if (!document) throw new Error(`No published schema has the $id ${id}`)
    let node = document
    for (const part of pointer.split('/').slice(1)) {
      node = node?.[part.replaceAll('~1', '/').replaceAll('~0', '~')]
      if (node === undefined) throw new Error(`${location} names nothing`)
    }
    return node
  }

  /** The named type at `location`, modeled once. */
  #named(location) {
    const name = this.names.get(location)
    if (!this.types.has(name)) {
      this.types.set(name, undefined)
      const type = this.#definition(this.node(location), location, name)
      for (const extra of this.also.get(location) ?? []) merged(type, this.#type(this.node(extra), extra, name), extra)
      this.types.set(name, {name, ...type})
    }
    return {kind: 'named', name}
  }

  /** What a named location is: a record or an enum. */
  #definition(node, location, name) {
    const type = this.#type(node, location, name)
    if (type.kind === 'record' || type.kind === 'enum') return type
    throw new Error(`${location} is named ${name}, but it is a ${type.kind}, not a record or an enum`)
  }

  /** The type of the schema `node` at `location`; `name` names a record it defines, should it define one. */
  #type(node, location, name) {
    // A named location reached inline (the request's `projection`) is its named type.
    if (this.names.has(location) && this.names.get(location) !== name) return this.#named(location)
    for (const keyword of Object.keys(node)) {
      if (!structural.has(keyword) && !validationOnly.has(keyword)) throw new Error(`${location} uses ${keyword}, which sdkgen doesn't map`)
    }
    const description = node.description
    if (node.$ref) return this.#reference(node, location, description)
    if (node.enum) return enumeration(node.enum, location, description)
    if (node.anyOf && !node.type && !node.properties) return this.#union(node, location, name, description)
    if (node.const !== undefined && !node.type) return enumeration([node.const], location, description)
    if (Array.isArray(node.type)) return this.#nullable(node, location, name, description)
    switch (node.type) {
      case 'object':
        return this.#object(node, location, name, description)
      case 'array':
        return {kind: 'array', items: this.#type(node.items ?? {}, `${location}/items`, name && `${name}Item`), description}
      case 'string':
      case 'boolean':
        return {kind: node.type, description}
      case 'integer':
        return {kind: 'integer', description}
      case 'number':
        // A number that can only be a whole one (protocolVersion's const 0) is an integer.
        return {kind: Number.isInteger(node.const) ? 'integer' : 'number', description}
      case undefined:
        if (Object.keys(node).every(keyword => keyword === 'description')) return {kind: 'json', description}
        break
      default:
        break
    }
    throw new Error(`${location} has a type sdkgen doesn't map: ${JSON.stringify(node.type)}`)
  }

  #reference(node, location, description) {
    const target = resolve(node.$ref, location)
    if (this.opaque.has(target)) return {kind: 'opaque', description}
    if (this.names.has(target)) return {...this.#named(target), description}
    const defined = this.node(target)
    const derived = definedRecord(target, defined)
    if (derived) {
      if ([...this.names.values()].includes(derived)) throw new Error(`${target}: two records would be named ${derived}`)
      this.names.set(target, derived)
      return {...this.#named(target), description}
    }
    const resolved = this.#type(defined, target, undefined)
    return {...resolved, description: description ?? resolved.description}
  }

  /** An `anyOf`: string constants are an enum, the JSON value union any JSON value. */
  #union(node, location, name, description) {
    const branches = node.anyOf.map(branch => (branch.$ref ? this.node(resolve(branch.$ref, location)) : branch))
    return union(branches, location, name, description)
  }

  /** `["string", "null"]`: a string that may be null. */
  #nullable(node, location, name, description) {
    const types = node.type.filter(type => type !== 'null')
    if (types.length !== 1 || node.type.length !== 2) {
      throw new Error(`${location} has the types ${node.type.join(', ')}, which sdkgen doesn't map`)
    }
    return {...this.#type({...node, type: types[0]}, location, name), nullable: true, description}
  }

  #object(node, location, name, description) {
    const additional = node.additionalProperties
    if (!node.properties) {
      if (additional === undefined || additional === true) return {kind: 'map', values: {kind: 'json'}, description}
      return {kind: 'map', values: this.#type(additional, `${location}/additionalProperties`, name && `${name}Value`), description}
    }
    if (!name) throw new Error(`${location} is a record nothing names: name it in tools/sdkgen/selection.mjs`)
    if (additional !== undefined && typeof additional !== 'boolean') {
      throw new Error(`${location} types its additional properties beside its own, which sdkgen doesn't map`)
    }
    constrainsOnly(node, location)
    const required = new Set(node.required ?? [])
    const fields = Object.entries(node.properties).map(([field, schema]) => {
      const fieldName = `${name}${pascalWords(field)}`
      const type = this.#field(schema, `${location}/properties/${field}`, fieldName)
      return {name: field, type, required: required.has(field), description: schema.description ?? type.description}
    })
    return {kind: 'record', fields, open: additional !== false, description}
  }

  /** A field's type: a record it defines inline is named after it and modeled once. */
  #field(schema, location, name) {
    const type = this.#type(schema, location, name)
    if (type.kind !== 'record') return type
    if (this.types.has(name)) throw new Error(`${location}: two records would be named ${name}`)
    const {nullable, ...record} = type
    this.types.set(name, {name, ...record})
    // A record or null: the reference is nullable, the record itself isn't.
    return {kind: 'named', name, description: type.description, ...(nullable ? {nullable} : {})}
  }
}
