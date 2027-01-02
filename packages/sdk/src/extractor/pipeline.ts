// The pipeline an extractor library runs: named stages over one shared context, which a team composes with its own
// (`before`, `after`, `replace`, `without`), and the graph the stages add items to.
import type {Entity} from '@githubnext/projections-schemas'
import {checkedJson, compareText, type Data} from './json.ts'
import {say} from './messages.ts'
import {ENTRIES_REACHED, gave, kept, snapshot, unmet, type Guarantee} from './guarantees.ts'
import {Namespace, type GuaranteeName, type StageName} from './names.ts'
import {stageFailure} from './stage-failure.ts'

export {checked, ENTRIES_REACHED, gave} from './guarantees.ts'
export type {Guarantee} from './guarantees.ts'
export {guarantee, guarantees, Namespace, stageNames} from './names.ts'
export type {GuaranteeName, Guarantees, StageName, StageNames} from './names.ts'

export type {Data} from './json.ts'

/** A typed entity drawn by an extractor stage. */
export interface Node<T extends object = Data> extends Pick<
  Entity,
  'labelFormat' | 'labelParts' | 'evidence' | 'confidence' | 'previousIds'
> {
  /** Its ID, `<namespace>:<key>`: stable across revisions, since a comparison matches items by ID. */
  readonly id: string
  /** What sort of item it is (`task`, `table`). */
  readonly kind: string
  /** Its name as a reader sees it. */
  readonly label: string
  /** Facts about the item itself, a JSON object; a comparison shows an item whose data changed as modified. */
  readonly data?: T
}

/** A typed relationship before its deterministic ID is assigned. */
export interface Edge<T extends object = Data> extends Pick<
  Entity,
  'labelFormat' | 'labelParts' | 'evidence' | 'confidence' | 'previousIds'
> {
  /** Its ID; `kind:from->to` unless given, which two relationships of one kind between the same items need. */
  readonly id?: string
  /** What sort of relationship it is (`depends-on`). */
  readonly kind: string
  /** The ID of the item it starts from. */
  readonly from: string
  /** The ID of the item it ends at. */
  readonly to: string
  /** Its name as a reader sees it, if it has one. */
  readonly label?: string
  /** Facts about the relationship itself, a JSON object. */
  readonly data?: T
}

/** A typed relationship with its deterministic ID. */
export interface Relationship<T extends object = Data> extends Edge<T> {
  /** Its ID, given or derived. */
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
  /** The namespaces only the extractor's own stages add items in: `draw` rejects them. */
  readonly reserved: readonly string[]

  /** An empty graph whose `reserved` namespaces are the extractor's own. */
  constructor(reserved: readonly string[]) {
    this.reserved = Object.freeze([...reserved])
  }

  /** Adds an entity in a namespace the extractor doesn't reserve, as a team's stage does; throws on a reserved one. */
  draw<T extends object>(node: Node<T>): void {
    const colon = node.id.indexOf(':')
    if (colon < 0) throw new RangeError(`Node ${JSON.stringify(node.id)} needs a namespace`)
    new Namespace(node.id.slice(0, colon), this.reserved).id(node.id.slice(colon + 1))
    this.entity(node)
  }

  /** Adds an entity in any namespace, reserved ones included: what the extractor's own stages use. */
  entity<T extends object>(node: Node<T>): void {
    checkNode(node)
    if (this.edges.has(node.id)) throw new Error(`Entity and relationship share ID ${JSON.stringify(node.id)}`)
    if (!this.nodes.has(node.id)) this.nodes.set(node.id, copyNode(node))
  }

  /** Adds a relationship; its ID is `kind:from->to` unless the edge gives one. */
  connect<T extends object>(edge: Edge<T>): void {
    if ([edge.kind, edge.from, edge.to].some(value => typeof value !== 'string' || !value.trim())) {
      throw new TypeError('An edge needs a kind and both endpoints')
    }
    const {id = relationshipId(edge.kind, edge.from, edge.to), kind, from, to, label} = edge
    const fields = givenFields(edge)
    if (typeof id !== 'string' || !id.trim()) throw new TypeError('A relationship needs a nonempty ID')
    if (fields.data !== undefined) checkData(fields.data)
    if (this.nodes.has(id)) throw new Error(`Entity and relationship share ID ${JSON.stringify(id)}`)
    const existing = this.edges.get(id)
    if (existing && (existing.kind !== kind || existing.from !== from || existing.to !== to)) {
      throw new Error(`Relationship ID ${JSON.stringify(id)} identifies different endpoints or kinds`)
    }
    if (!existing) {
      this.edges.set(id, structuredClone({id, kind, from, to, ...(label === undefined ? {} : {label}), ...fields}))
    }
  }

  /** Its entities, sorted by ID. */
  entities(): Node[] {
    return [...this.nodes.values()].toSorted(compareId).map(node => structuredClone(node))
  }

  /** Its relationships, sorted by ID. */
  relationships(): Relationship[] {
    return [...this.edges.values()].toSorted(compareId).map(edge => structuredClone(edge))
  }
}

function checkData(data: unknown): asserts data is Data {
  if (typeof data !== 'object' || data === null || Array.isArray(data)) throw new TypeError('Item data must be a JSON object')
  checkedJson(data)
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
  const {id, kind, label} = node
  const fields = givenFields(node)
  if (fields.data !== undefined) checkData(fields.data)
  return structuredClone({id, kind, label, ...fields})
}

/** The fields an item may leave out that the graph keeps, in the order it writes them after the label. */
const optionalFields = ['labelFormat', 'labelParts', 'data', 'evidence', 'confidence', 'previousIds'] as const
type OptionalFields<T extends object = Data> = Pick<Node<T>, (typeof optionalFields)[number]>

/** The optional fields `item` gives, read once each (a getter may back one) and left out when undefined. */
function givenFields(item: OptionalFields<object>): OptionalFields {
  const given: Record<string, unknown> = {}
  for (const name of optionalFields) {
    const value = item[name]
    if (value !== undefined) given[name] = value
  }
  return given
}

function compareId(left: {id: string}, right: {id: string}): number {
  return compareText(left.id, right.id)
}

/** A starting point and the typed steps a reach stage follows. */
export interface Entry<Step> extends Node {
  /** The steps it runs, in the order they were added. */
  readonly steps: readonly Step[]
  /** Adds a step it runs; fails once the entries are sealed. */
  readonly run: (step: Step) => void
}

/** The state the stages of one run share: the library's analysis, the graph and the entries. */
export class Context<Analysis, Step = never> {
  /** The model the extractor read the revision into, which its stages read. */
  readonly analysis: Analysis
  /** The items the stages add: the extraction's entities and relationships. */
  readonly graph: Graph
  /** The extraction's metadata, which stages may add to. */
  readonly metadata: Data = {}
  private readonly startingPoints = new Map<string, Entry<Step>>()
  /** The guarantees the stages that have run gave. */
  private readonly given = new Set<string>()

  /** A context for one run over `analysis`, with a graph whose `reserved` namespaces are the extractor's own. */
  constructor(analysis: Analysis, reserved: readonly string[]) {
    this.analysis = analysis
    this.graph = new Graph(reserved)
  }

  /**
   * Adds an entry point `namespace:key` that runs `steps`, as a team's stage does, in a namespace the extractor doesn't
   * reserve. An entry added again keeps its first label and data and gains the new steps.
   */
  addEntry(namespace: string, key: string, label: string, data: object, steps: readonly Step[]): Entry<Step> {
    const id = new Namespace(namespace, this.graph.reserved).id(key)
    return this.entry({id, kind: namespace, label, data}, steps)
  }

  /** Adds an entry point in any namespace, reserved ones included: what the extractor's own stages use. */
  entry<T extends object>(node: Node<T>, steps: readonly Step[]): Entry<Step> {
    if (this.given.has(ENTRIES_REACHED)) throw new Error('Entries cannot be added after reach; put the stage before reach')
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
        if (this.given.has(ENTRIES_REACHED)) throw new Error('Entry steps cannot be added after reach')
        if (!entrySteps.includes(step)) entrySteps.push(step)
      },
    }
    for (const step of steps) entry.run(step)
    this.startingPoints.set(node.id, entry)
    return entry
  }

  /** The entries added so far. */
  entries(): readonly Entry<Step>[] {
    return [...this.startingPoints.values()]
  }

  /** Called by a reach stage before consuming entries: it gives {@link ENTRIES_REACHED}, as declaring it does. */
  sealEntries(): void {
    this.gave([ENTRIES_REACHED])
  }

  /** Whether a stage that has run gave the guarantee `name`. */
  has(name: GuaranteeName): boolean {
    return this.given.has(name)
  }

  /** That a stage that has run gave `names`: what the pipeline records as each stage finishes. */
  gave(names: readonly GuaranteeName[]): void {
    for (const name of names) this.given.add(name)
  }

  /** Draw entries even when the pipeline has no reach stage. */
  finish(): void {
    this.sealEntries()
    for (const {steps: _steps, run: _run, ...entry} of this.startingPoints.values()) this.graph.entity(entry)
  }
}

/** A named stage of a pipeline: an operation over the shared context, run in the pipeline's order. */
export interface Stage<Analysis, Step = never> {
  /** Its name: the extractor's namespace and its own (`turbo/tasks`). */
  readonly name: StageName
  /** What it does over the shared context; what it throws fails the run, naming the stage. */
  readonly run: (context: Context<Analysis, Step>) => void | Promise<void>
  /** The guarantees it gives the stages after it, each checked after it runs when it carries a check. */
  readonly gives?: readonly (GuaranteeName | Guarantee<Analysis, Step>)[]
  /** The guarantees it needs a stage before it to give. */
  readonly needs?: readonly GuaranteeName[]
}

/** Throws when a stage of `stages` has no name, or two have one name. */
function named(stages: readonly {readonly name: string}[]): void {
  const names = new Set<string>()
  for (const stage of stages) {
    // A JavaScript caller's stage may have no name, which the type rules out.
    const name: unknown = stage.name
    if (typeof name !== 'string' || !name) throw new Error('A stage needs a name')
    if (names.has(stage.name)) {
      throw new Error(say('stageDuplicate', {name: stage.name, stages: stages.map(each => each.name).join(', ')}))
    }
    names.add(stage.name)
  }
}

/** Immutable, ordered named stages. */
export class Pipeline<Analysis, Step = never> {
  /** Its stages, in the order they run. */
  readonly stages: readonly Stage<Analysis, Step>[]

  /** A pipeline of `stages`, in order; throws when two have one name. */
  constructor(stages: readonly Stage<Analysis, Step>[] = []) {
    named(stages)
    this.stages = Object.freeze(
      stages.map(stage => {
        const {name, run, gives = [], needs = []} = stage
        return Object.freeze({
          name,
          run: (context: Context<Analysis, Step>) => run.call(stage, context),
          gives: Object.freeze(gives.map(snapshot)),
          needs: Object.freeze([...needs]),
        })
      }),
    )
  }

  /** The position of the stage named `name`; without one, the pipeline fails, saying where (`place`) it was to go. */
  private index(name: string, place: string): number {
    const index = this.stages.findIndex(stage => stage.name === name)
    if (index < 0) {
      throw new Error(say('stageMissing', {place, name, stages: this.stages.map(stage => stage.name).join(', ')}))
    }
    return index
  }

  /** A new pipeline with `add` before the stage named `name`; throws when it has no such stage, or a name twice. */
  before(name: StageName, ...add: Stage<Analysis, Step>[]): Pipeline<Analysis, Step> {
    const index = this.index(name, 'before')
    return new Pipeline([...this.stages.slice(0, index), ...add, ...this.stages.slice(index)])
  }

  /** A new pipeline with `add` after the stage named `name`; throws when it has no such stage, or a name twice. */
  after(name: StageName, ...add: Stage<Analysis, Step>[]): Pipeline<Analysis, Step> {
    const index = this.index(name, 'after') + 1
    return new Pipeline([...this.stages.slice(0, index), ...add, ...this.stages.slice(index)])
  }

  /**
   * A new pipeline with `stage` in place of the one named `name`; throws when it has no such stage, when `stage` has
   * another stage's name, or else when it doesn't give each guarantee the one it replaces gave. A guarantee `stage` gives without a check keeps the replaced
   * stage's.
   */
  replace(name: StageName, stage: Stage<Analysis, Step>): Pipeline<Analysis, Step> {
    const index = this.index(name, 'in place of')
    // A name the replacement repeats is the composition's failure before any guarantee it drops.
    named([...this.stages.slice(0, index), stage, ...this.stages.slice(index + 1)])
    const replacement = this.stages[index] ? kept(this.stages[index], stage) : stage
    return new Pipeline([...this.stages.slice(0, index), replacement, ...this.stages.slice(index + 1)])
  }

  /** A new pipeline without the stage named `name`; throws when it has no such stage. */
  without(name: StageName): Pipeline<Analysis, Step> {
    const index = this.index(name, 'without')
    return new Pipeline([...this.stages.slice(0, index), ...this.stages.slice(index + 1)])
  }

  /**
   * Throws, with the SDK contract's words, when a stage needs a guarantee no stage before it gives: the first such need,
   * in the order the stages run (decision 0231).
   */
  check(): void {
    const failure = unmet(this.stages)
    if (failure !== undefined) throw new Error(failure)
  }

  /**
   * Checks the pipeline's guarantees ({@link Pipeline.check}), then runs each stage over `context`, in order, awaiting
   * each, then draws the context's entries. A stage's failure rejects with `Stage "<name>" failed`, the stage's error as
   * its `cause`; a guarantee it gives whose check then finds it doesn't hold rejects with the SDK contract's words.
   */
  async run(context: Context<Analysis, Step>): Promise<void> {
    this.check()
    for (const stage of this.stages) {
      try {
        await stage.run(context)
      } catch (error) {
        throw stageFailure(stage.name, error)
      }
      gave(stage, context)
    }
    context.finish()
  }
}
