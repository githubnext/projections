// One revision of an architecture indexed for its card facts (see `dossierBadges`): each component's flow steps, the
// kinds of its entry points, the flags each component checks, and the outside systems each reaches itself.
import type {Entity, Extraction} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import {boundaryKind, reachKind} from './reach-sources.js'

/** The relationship kind that says a component checks a feature flag: `gated-by`, from the component to the flag. */
export const flagKind = 'gated-by'
/** Containment, drawn as boundaries: no step of a flow. */
const containsKind = 'contains'

/** One revision's relationships, indexed for the facts. */
export interface DossierGraph {
  entities: ReadonlyMap<string, Entity>
  /** Each component's flow steps: every relationship but containment, reach and flag checks. */
  forward: ReadonlyMap<string, readonly string[]>
  backward: ReadonlyMap<string, readonly string[]>
  /** The kinds of the entry points: those the reach view lists (see `reachedOn`). */
  entryKinds: ReadonlySet<string>
  /** The flags each component checks itself. */
  gates: ReadonlyMap<string, readonly string[]>
  /** The outside systems each component reaches itself, by name, with the calls it takes (one: it calls them). */
  crossings: ReadonlyMap<string, ReadonlyMap<string, number>>
  /** The components drawn inside a boundary (a package, a module): the cards the facts are for. */
  contained: ReadonlySet<string>
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [])

function push<T>(map: Map<string, T[]>, key: string, value: T) {
  const list = map.get(key)
  if (list) list.push(value)
  else map.set(key, [value])
}

function credit(crossings: Map<string, Map<string, number>>, id: string, system: string, calls: number) {
  const reached = crossings.get(id) ?? new Map<string, number>()
  if (calls < (reached.get(system) ?? Number.POSITIVE_INFINITY)) reached.set(system, calls)
  crossings.set(id, reached)
}

/**
 * The name a component's package goes by in a path: the last segment of its container's import path (`data.importPath`)
 * or label (`internal/orders` is `orders`).
 */
function packageName(container: Entity | undefined): string | undefined {
  const named = isRecord(container?.data) && typeof container.data.importPath === 'string' ? container.data.importPath : container?.label
  return named?.split('/').at(-1)
}

/**
 * The names a path may give a function: as its card is labelled (`Place`, `Orders.Place`), or, outside any type, after
 * its package, as `go-request-flows`' boundary reach names one (`orders.Place`).
 */
const pathNames = (name: string, inPackage: string | undefined) =>
  inPackage && !name.includes('.') ? [name, `${inPackage}.${name}`] : [name]

/**
 * The cards a `reaches` relationship's `data.path` names, from its entry point to the component that crosses into the
 * boundary (`via`): each name is a step to a callee it names, or, for the entry point's own label or a function its card
 * folds in (`data.folds`), no step. A function is named by its label or, outside any type, after its package
 * (`pathNames`), its own package's name, never another's. A path any of whose names can't be followed names none.
 */
function pathCards(
  entry: string,
  path: readonly string[],
  entities: ReadonlyMap<string, Entity>,
  forward: ReadonlyMap<string, readonly string[]>,
  packageOf: (id: string) => string | undefined,
): string[] | undefined {
  const names = (id: string) => pathNames(entities.get(id)?.label ?? id, packageOf(id))
  const cards = [entry]
  for (const name of path) {
    const current = cards.at(-1) ?? entry
    const entity = entities.get(current)
    if (names(current).includes(name)) continue
    const next = (forward.get(current) ?? []).filter(id => names(id).includes(name)).toSorted(compareIds)[0]
    if (next !== undefined) cards.push(next)
    else {
      const folds = strings(isRecord(entity?.data) ? entity.data.folds : undefined)
      if (!folds.some(fold => pathNames(fold, packageOf(current)).includes(name))) return undefined
    }
  }
  return cards
}

/** One revision's graph for the facts (see `DossierGraph`). */
export function dossierGraph(extraction: Extraction): DossierGraph {
  const entities = new Map(extraction.entities.map(entity => [entity.id, entity]))
  const forward = new Map<string, string[]>()
  const backward = new Map<string, string[]>()
  const gates = new Map<string, string[]>()
  const contained = new Set<string>()
  const container = new Map<string, string>()
  const flagged = new Set<string>()
  const entryKinds = new Set<string>()
  const reached: (typeof extraction.relationships)[number][] = []
  for (const relationship of extraction.relationships) {
    if (relationship.kind === containsKind) {
      contained.add(relationship.to)
      container.set(relationship.to, relationship.from)
    } else if (relationship.kind === flagKind) {
      push(gates, relationship.from, relationship.to)
      flagged.add(relationship.to)
    } else if (relationship.kind === reachKind) {
      if (entities.get(relationship.to)?.kind !== boundaryKind) continue
      reached.push(relationship)
      const from = entities.get(relationship.from)
      if (from) entryKinds.add(from.kind)
    } else {
      push(forward, relationship.from, relationship.to)
      push(backward, relationship.to, relationship.from)
    }
  }
  // A module without `reaches` relationships still lists what its entry points reach in `metadata.reaches`.
  const metadata: unknown = extraction.metadata
  if (isRecord(metadata) && isRecord(metadata.reaches)) {
    for (const id of Object.keys(metadata.reaches)) {
      const entity = entities.get(id)
      if (entity) entryKinds.add(entity.kind)
    }
  }
  const crossings = new Map<string, Map<string, number>>()
  const packageOf = (id: string) => {
    const parent = container.get(id)
    return parent === undefined ? undefined : packageName(entities.get(parent))
  }
  // Each `reaches` path credits every card along it with the boundary, the calls from it to the one that crosses, and one more.
  for (const relationship of reached) {
    const data = isRecord(relationship.data) ? relationship.data : {}
    const boundary = entities.get(relationship.to)
    if (!boundary) continue
    const system = isRecord(boundary.data) && typeof boundary.data.system === 'string' ? boundary.data.system : boundary.label
    const cards = pathCards(relationship.from, strings(data.path), entities, forward, packageOf)
    if (!cards) continue
    for (const [index, id] of cards.entries()) credit(crossings, id, system, cards.length - index)
  }
  // A step to a component outside every boundary that leads nowhere further (a store, an outside service) crosses into it.
  for (const [from, targets] of forward) {
    for (const to of targets) {
      const target = entities.get(to)
      if (!target || contained.has(to) || forward.has(to) || flagged.has(to) || entryKinds.has(target.kind)) continue
      credit(crossings, from, target.label, 1)
    }
  }
  return {entities, forward, backward, entryKinds, gates, crossings, contained}
}
