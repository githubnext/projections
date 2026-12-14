// One revision of an architecture indexed for its card facts (see `dossierBand`): each component's flow steps, the
// kinds of its entry points, the flags each component checks, and the outside systems each reaches itself.
import type {Entity, Extraction} from '@githubnext/projections-schemas'
import {boundaryKind, reachKind} from './reach-sources.js'
import {packageName, pathCards} from './dossier-paths.js'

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
  /** Boundary or direct sink supplying a system's display metadata. */
  systems: ReadonlyMap<string, Entity>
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
  // A module without `reaches` relationships still lists what its entry points reach in `metadata.reaches`, which, as
  // in the reach view (`reachedOn`), counts only then.
  const metadata: unknown = extraction.metadata
  if (!reached.length && isRecord(metadata) && isRecord(metadata.reaches)) {
    for (const id of Object.keys(metadata.reaches)) {
      const entity = entities.get(id)
      if (entity) entryKinds.add(entity.kind)
    }
  }
  const crossings = new Map<string, Map<string, number>>()
  const systems = new Map<string, Entity>()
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
    systems.set(system, boundary)
    for (const [index, id] of cards.entries()) credit(crossings, id, system, cards.length - index)
  }
  // A step to a component outside every boundary that leads nowhere further (a store, an outside service) crosses into it.
  for (const [from, targets] of forward) {
    for (const to of targets) {
      const target = entities.get(to)
      if (!target || contained.has(to) || forward.has(to) || flagged.has(to) || entryKinds.has(target.kind)) continue
      credit(crossings, from, target.label, 1)
      if (!systems.has(target.label)) systems.set(target.label, target)
    }
  }
  return {entities, forward, backward, entryKinds, gates, crossings, contained, systems}
}
