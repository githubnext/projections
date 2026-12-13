/** Shared composition primitives for typed extractor libraries. */
import type {Entity} from '@githubnext/projections-schemas'

/** JSON values accepted by the extraction protocol. */
export type Json = null | boolean | number | string | Json[] | {[key: string]: Json}
export type Data = {[key: string]: Json}

/** Canonical JSON, rejecting values the extraction protocol cannot represent. */
export function canonicalJson(value: unknown): string {
  const ancestors = new Set<object>()
  function encode(item: unknown): string {
    if (item === null || typeof item === 'string' || typeof item === 'boolean') return JSON.stringify(item)
    if (typeof item === 'number') {
      if (!Number.isFinite(item) || Math.abs(item) > Number.MAX_SAFE_INTEGER) throw new TypeError('JSON numbers must be finite and safe')
      return JSON.stringify(item)
    }
    if (typeof item !== 'object') throw new TypeError(`Not a JSON value: ${typeof item}`)
    if (ancestors.has(item)) throw new TypeError('JSON cannot contain a cycle')
    ancestors.add(item)
    try {
      if (Array.isArray(item)) return `[${Array.from(item, encode).join(',')}]`
      if (Object.getPrototypeOf(item) !== Object.prototype && Object.getPrototypeOf(item) !== null) {
        throw new TypeError('JSON objects must be plain objects')
      }
      if (Object.getOwnPropertySymbols(item).length) throw new TypeError('JSON objects cannot have symbol keys')
      const entries = Object.entries(item).toSorted(([left], [right]) => compareText(left, right))
      return `{${entries.map(([key, child]) => `${JSON.stringify(key)}:${encode(child)}`).join(',')}}`
    } finally {
      ancestors.delete(item)
    }
  }
  return encode(value)
}

/** An extension's prefix; built-ins reserve their own prefixes. */
export class Namespace {
  readonly name: string

  constructor(name: string, reserved: readonly string[]) {
    if (!/^[a-z][a-z0-9]*(-[a-z0-9]+)*$/u.test(name)) throw new RangeError(`Invalid namespace ${JSON.stringify(name)}`)
    if (reserved.includes(name)) throw new RangeError(`Namespace ${JSON.stringify(name)} is reserved by the built-in`)
    this.name = name
  }

  id(key: string): string {
    if (typeof key !== 'string' || !key) throw new RangeError(`Namespace ${this.name} needs a nonempty key`)
    return `${this.name}:${key}`
  }
}

export interface Node<T extends object = Data> extends Pick<Entity, 'evidence' | 'confidence' | 'previousIds'> {
  readonly id: string
  readonly kind: string
  readonly label: string
  readonly data?: T
}

export interface Edge<T extends object = Data> extends Pick<Entity, 'evidence' | 'confidence' | 'previousIds'> {
  readonly kind: string
  readonly from: string
  readonly to: string
  readonly data?: T
}

export interface Relationship<T extends object = Data> extends Edge<T> {
  readonly id: string
}

/** The same relationship ID convention as the Go pilot. */
export function relationshipId(kind: string, from: string, to: string): string {
  return `${kind}:${from}->${to}`
}

/** An extraction's items, kept once by ID and returned in ID order. */
export class Graph {
  private readonly nodes = new Map<string, Node>()
  private readonly edges = new Map<string, Relationship>()
  readonly reserved: readonly string[]

  constructor(reserved: readonly string[]) {
    this.reserved = Object.freeze([...reserved])
  }

  /** Draw an extension item in an unreserved namespace. */
  draw<T extends object>(node: Node<T>): void {
    const colon = node.id.indexOf(':')
    if (colon < 0) throw new RangeError(`Node ${JSON.stringify(node.id)} needs a namespace`)
    new Namespace(node.id.slice(0, colon), this.reserved).id(node.id.slice(colon + 1))
    this.entity(node)
  }

  /** Add a built-in item. Like the Go pilot's Entity, this is a low-level escape hatch. */
  entity<T extends object>(node: Node<T>): void {
    checkNode(node)
    if (!this.nodes.has(node.id)) this.nodes.set(node.id, copyNode(node))
  }

  connect<T extends object>(edge: Edge<T>): void {
    if ([edge.kind, edge.from, edge.to].some(value => typeof value !== 'string' || !value.trim())) {
      throw new TypeError('An edge needs a kind and both endpoints')
    }
    const {data, ...fields} = edge
    if (data !== undefined) checkData(data)
    const id = relationshipId(edge.kind, edge.from, edge.to)
    if (!this.edges.has(id)) this.edges.set(id, structuredClone({...fields, id, ...(data === undefined ? {} : {data})}))
  }

  entities(): Node[] {
    return [...this.nodes.values()].toSorted(compareId).map(node => structuredClone(node))
  }

  relationships(): Relationship[] {
    return [...this.edges.values()].toSorted(compareId).map(edge => structuredClone(edge))
  }
}

function checkData(data: unknown): asserts data is Data {
  if (typeof data !== 'object' || data === null || Array.isArray(data)) throw new TypeError('Item data must be a JSON object')
  canonicalJson(data)
}

function checkNode(node: Node<object>): void {
  if (
    typeof node.id !== 'string' ||
    !node.id.trim() ||
    typeof node.kind !== 'string' ||
    !node.kind.trim() ||
    typeof node.label !== 'string'
  ) {
    throw new TypeError('A node needs an id, kind and label')
  }
  if (node.data !== undefined) checkData(node.data)
}

function copyNode(node: Node<object>): Node {
  const {data, ...fields} = node
  if (data === undefined) return structuredClone(fields)
  checkData(data)
  return structuredClone({...fields, data})
}

function compareId(left: {id: string}, right: {id: string}): number {
  return compareText(left.id, right.id)
}

function compareText(left: string, right: string): number {
  if (left < right) return -1
  if (left > right) return 1
  return 0
}

/** A starting point and the typed steps a reach pass follows. */
export interface Entry<Step> extends Node {
  readonly steps: readonly Step[]
  run(step: Step): void
}

/** The state shared by passes in one run. */
export class Flow<Analysis, Step = never> {
  readonly analysis: Analysis
  readonly graph: Graph
  readonly metadata: Data = {}
  private readonly startingPoints = new Map<string, Entry<Step>>()
  private entriesSealed = false

  constructor(analysis: Analysis, reserved: readonly string[]) {
    this.analysis = analysis
    this.graph = new Graph(reserved)
  }

  addEntry<T extends object>(namespace: string, key: string, label: string, data: T, steps: readonly Step[]): Entry<Step> {
    const id = new Namespace(namespace, this.graph.reserved).id(key)
    return this.entry({id, kind: namespace, label, data}, steps)
  }

  /** Add a built-in entry, including one in a reserved namespace. */
  entry<T extends object>(node: Node<T>, steps: readonly Step[]): Entry<Step> {
    if (this.entriesSealed) throw new Error('Entries cannot be added after reach; put the pass before reach')
    checkNode(node)
    const existing = this.startingPoints.get(node.id)
    if (existing) {
      for (const step of steps) existing.run(step)
      return existing
    }
    const entrySteps: Step[] = []
    const entry: Entry<Step> = {
      ...copyNode(node),
      get steps() {
        return [...entrySteps]
      },
      run: step => {
        if (this.entriesSealed) throw new Error('Entry steps cannot be added after reach')
        if (!entrySteps.includes(step)) entrySteps.push(step)
      },
    }
    for (const step of steps) entry.run(step)
    this.startingPoints.set(node.id, entry)
    return entry
  }

  entries(): readonly Entry<Step>[] {
    return [...this.startingPoints.values()]
  }

  /** Called by a reach pass before consuming entries. */
  sealEntries(): void {
    this.entriesSealed = true
  }

  /** Draw entries even when the composition has no reach pass. */
  finish(): void {
    this.sealEntries()
    for (const {steps: _steps, run: _run, ...entry} of this.startingPoints.values()) this.graph.entity(entry)
  }
}

export interface Pass<Analysis, Step = never> {
  readonly name: string
  run(flow: Flow<Analysis, Step>): void | Promise<void>
}

/** Immutable, ordered named passes. */
export class Passes<Analysis, Step = never> {
  readonly passes: readonly Pass<Analysis, Step>[]

  constructor(passes: readonly Pass<Analysis, Step>[] = []) {
    const names = new Set<string>()
    for (const pass of passes) {
      if (!pass.name || names.has(pass.name)) throw new Error(`Pass names must be nonempty and unique: ${JSON.stringify(pass.name)}`)
      names.add(pass.name)
    }
    this.passes = Object.freeze([...passes])
  }

  private index(name: string): number {
    const index = this.passes.findIndex(pass => pass.name === name)
    if (index < 0) throw new Error(`No pass ${JSON.stringify(name)}; available: ${this.passes.map(pass => pass.name).join(', ')}`)
    return index
  }

  before(name: string, ...add: Pass<Analysis, Step>[]): Passes<Analysis, Step> {
    const index = this.index(name)
    return new Passes([...this.passes.slice(0, index), ...add, ...this.passes.slice(index)])
  }

  after(name: string, ...add: Pass<Analysis, Step>[]): Passes<Analysis, Step> {
    const index = this.index(name) + 1
    return new Passes([...this.passes.slice(0, index), ...add, ...this.passes.slice(index)])
  }

  replace(name: string, pass: Pass<Analysis, Step>): Passes<Analysis, Step> {
    const index = this.index(name)
    return new Passes([...this.passes.slice(0, index), pass, ...this.passes.slice(index + 1)])
  }

  without(name: string): Passes<Analysis, Step> {
    const index = this.index(name)
    return new Passes([...this.passes.slice(0, index), ...this.passes.slice(index + 1)])
  }

  async run(flow: Flow<Analysis, Step>): Promise<void> {
    for (const pass of this.passes) {
      try {
        await pass.run(flow)
      } catch (error) {
        throw new Error(`Pass ${JSON.stringify(pass.name)} failed`, {cause: error})
      }
    }
    flow.finish()
  }
}
