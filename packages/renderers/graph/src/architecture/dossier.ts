// What a reviewer asks of a component, read from the architecture's own relationships: the entry points whose flows run
// it (**Runs in**), the outside systems it reaches within a few calls (**Reaches**) and the feature flags it or its
// callers check (**Flags**), as a recessed section on its card.
import type {Entity} from '@githubnext/projections-schemas'
import {
  compareIds,
  entryIcons,
  isCardIconName,
  systemDisc,
  type CardBandRow,
  type ComparisonModel,
  type SummaryNoun,
} from '@githubnext/projections-renderer-kit'
import type {DossierGraph} from './dossier-graph.js'

const byKind = new Map(Object.entries(entryIcons))

/** Which facts each card shows, and how many calls each looks. */
export interface DossierOptions {
  runsIn: boolean
  reaches: boolean
  reachCalls: number
  flags: boolean
  flagCalls: number
}

/** The components `from` leads to through `edges`, each with the fewest steps, up to `limit` steps; entry points end a walk. */
function walk(graph: DossierGraph, from: string, edges: ReadonlyMap<string, readonly string[]>, limit: number) {
  const seen = new Map([[from, 0]])
  let frontier = [from]
  for (let steps = 1; frontier.length && steps <= limit; steps++) {
    const next: string[] = []
    for (const id of frontier) {
      for (const neighbour of edges.get(id) ?? []) {
        if (seen.has(neighbour)) continue
        seen.set(neighbour, steps)
        if (!graph.entryKinds.has(graph.entities.get(neighbour)?.kind ?? '')) next.push(neighbour)
      }
    }
    frontier = next
  }
  return seen
}

/** The entry points whose flows run a component, nearest first, then by label. */
export function runsIn(graph: DossierGraph, id: string): {id: string; steps: number}[] {
  const found: {id: string; steps: number}[] = []
  for (const [caller, steps] of walk(graph, id, graph.backward, Number.POSITIVE_INFINITY)) {
    if (caller !== id && graph.entryKinds.has(graph.entities.get(caller)?.kind ?? '')) found.push({id: caller, steps})
  }
  const label = (entry: string) => graph.entities.get(entry)?.label ?? entry
  return found.toSorted((a, b) => a.steps - b.steps || compareIds(label(a.id), label(b.id)) || compareIds(a.id, b.id))
}

/** The outside systems a component reaches within `calls` calls, nearest first, then by name. */
export function reaches(graph: DossierGraph, id: string, calls: number): {system: string; calls: number}[] {
  const found = new Map<string, number>()
  for (const [callee, steps] of walk(graph, id, graph.forward, calls - 1)) {
    for (const [system, crossing] of graph.crossings.get(callee) ?? []) {
      const total = steps + crossing
      if (total <= calls && total < (found.get(system) ?? Number.POSITIVE_INFINITY)) found.set(system, total)
    }
  }
  return [...found]
    .map(([system, total]) => ({system, calls: total}))
    .toSorted((a, b) => a.calls - b.calls || compareIds(a.system, b.system))
}

/** The feature flags a component or a caller within `calls` calls checks, nearest first, then by label. */
export function flags(graph: DossierGraph, id: string, calls: number): string[] {
  const found = new Map<string, number>()
  for (const [caller, steps] of walk(graph, id, graph.backward, calls)) {
    for (const flag of graph.gates.get(caller) ?? []) if (steps < (found.get(flag) ?? Number.POSITIVE_INFINITY)) found.set(flag, steps)
  }
  const label = (flag: string) => graph.entities.get(flag)?.label ?? flag
  return [...found].toSorted(([a, x], [b, y]) => x - y || compareIds(label(a), label(b))).map(([flag]) => label(flag))
}

/** What the facts can say of a document: whether it has entry points, outside systems and flag checks. */
export interface DossierFacts {
  runsIn: boolean
  reaches: boolean
  flags: boolean
}

/** Which facts any revision of a document can show. */
export function dossierFacts(graphs: readonly DossierGraph[]): DossierFacts {
  return {
    runsIn: graphs.some(graph => graph.entryKinds.size > 0),
    reaches: graphs.some(graph => graph.crossings.size > 0),
    flags: graphs.some(graph => graph.gates.size > 0),
  }
}

/** A count, then what it counts in the singular or plural. */
const counted = (count: number, singular: string, plural: string, locale: string | undefined) =>
  `${count.toLocaleString(locale)} ${count === 1 ? singular : plural}`

/** Full membership in one revision: the band compares both sets before choosing which names to show. */
export function dossierBand(
  graph: DossierGraph,
  entity: Entity,
  options: DossierOptions,
  noun: (kind: string) => SummaryNoun | undefined,
  locale?: string,
  icons?: ReadonlyMap<string, string>,
): CardBandRow[] {
  if (!graph.contained.has(entity.id) || graph.entryKinds.has(entity.kind)) return []
  const rows: CardBandRow[] = []
  const word = (kind: string) => noun(kind)?.singular ?? kind
  if (options.runsIn) {
    const entries = runsIn(graph, entity.id)
    const items = entries.map(({id}) => {
      const entry = graph.entities.get(id)
      if (!entry) throw new Error(`Missing entry point: ${id}`)
      const custom = icons?.get(entry.kind)
      const fallback = byKind.get(entry.kind) ?? 'play'
      return {name: entry.label, icon: isCardIconName(custom) ? custom : fallback, note: word(entry.kind)}
    })
    if (items.length) rows.push({label: 'Runs in', icon: 'play', items})
  }
  if (options.reaches) {
    const systems = reaches(graph, entity.id, options.reachCalls)
    const discs = systems.map(({system}) => {
      const sink = graph.systems.get(system)
      const kind = sink?.kind === 'web-service' ? 'http' : sink?.kind
      return systemDisc(system, sink?.data?.category ?? kind, sink?.data?.icon)
    })
    const within = counted(options.reachCalls, 'call', 'calls', locale)
    rows.push({label: 'Reaches', icon: 'arrow-up-right', discs, empty: `nothing outside within ${within}`})
  }
  if (options.flags) {
    const checked = flags(graph, entity.id, options.flagCalls)
    if (checked.length) {
      rows.push({label: 'Flags', icon: 'flag', items: checked.map(name => ({name})), more: {singular: 'flag', plural: 'flags'}})
    }
  }
  return rows
}

/**
 * Each card's facts in the revision its entity belongs to: the entity's own object names its revision in a comparison
 * (the rows of `models`, a document and the view of it drawn); an entity from elsewhere reads After, else Before.
 */
export function dossierOf(models: readonly ComparisonModel[], graphs: {before: DossierGraph; after: DossierGraph}) {
  const sides = new WeakMap<Entity, 'before' | 'after'>()
  for (const row of models.flatMap(model => model.entities)) {
    if (row.before) sides.set(row.before, 'before')
    if (row.after) sides.set(row.after, 'after')
  }
  return (entity: Entity): DossierGraph => {
    const side = sides.get(entity)
    if (side) return graphs[side]
    return graphs.after.entities.has(entity.id) ? graphs.after : graphs.before
  }
}
