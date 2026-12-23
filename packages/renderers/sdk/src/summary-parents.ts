import type {Extraction, Relationship} from '@githubnext/projections-schemas'
import type {SummaryParent} from './protocol.js'
import type {SummaryKindCount} from './summary-distinct.js'
import type {SummaryCount, SummarySubject} from './summary.js'

/** A figure the summary shows, in the summary's default order, with what may place it after another (`subsetOrder`). */
export interface PlacedFigure<T> {
  /** The kind the figure counts. */
  count: Pick<SummaryCount, 'collection' | 'kind'>
  /** The figure as the summary sends it. */
  item: T
  /** The parent its noun declares, if any. */
  parent?: SummaryParent | undefined
  /** The key its kind counts by, when the figure counts by key (`keyedFact`). */
  distinct?: SummaryKindCount['distinct'] | undefined
}

type End = 'from' | 'to'

/** A revision's relationships by kind and its entities' kinds by ID, read once for every figure. */
interface Revision {
  relationships: ReadonlyMap<string, readonly Relationship[]>
  kinds: ReadonlyMap<string, string>
}

const figureKey = (collection: string, kind: string) => `${collection}:${kind}`

/**
 * `figures` (in the summary's default order) with each count of a subset of another kind's items directly after that
 * kind's count: its parent. A parent is the one a figure's noun declares (`parent`; `false` declares none), else the
 * one the data shows for a relationship kind whose figure is really a count of entities of one kind (`derivedParent`).
 * Subsets of one parent keep their default order among themselves, and a subset may have subsets of its own. A parent
 * the summary has no figure of places nothing, and a chain of parents that comes back round leaves the figure that
 * would close it in its own place. Words never place a figure: only kinds and the data do.
 */
export function subsetOrder<T>(subject: SummarySubject, figures: readonly PlacedFigure<T>[]): T[] {
  const index = new Map(figures.map((figure, at) => [figureKey(figure.count.collection, figure.count.kind), at]))
  let revisions: Revision[] | undefined
  const read = () => (revisions ??= revisionsOf(subject))
  const shown = (kind: string) => index.has(figureKey('entities', kind))
  const parents = figures.map((figure, at) => {
    const found = parentOf(figure, index, () => derivedParent(read(), figure, shown))
    return found === at ? undefined : found
  })
  for (let at = 0; at < parents.length; at++) {
    const seen = new Set([at])
    let next = parents[at]
    while (next !== undefined && !seen.has(next)) {
      seen.add(next)
      next = parents[next]
    }
    if (next === at) parents[at] = undefined
  }
  const children = new Map<number, {at: number; item: T}[]>()
  figures.forEach(({item}, at) => {
    const parent = parents[at]
    if (parent !== undefined) children.set(parent, [...(children.get(parent) ?? []), {at, item}])
  })
  const ordered: T[] = []
  const place = (at: number, item: T) => {
    ordered.push(item)
    for (const child of children.get(at) ?? []) place(child.at, child.item)
  }
  figures.forEach(({item}, at) => {
    if (parents[at] === undefined) place(at, item)
  })
  return ordered
}

/** The index of a figure's parent: the one it declares (`false` none), else for a relationship kind the derived one. */
function parentOf<T>(figure: PlacedFigure<T>, index: ReadonlyMap<string, number>, derived: () => string | undefined): number | undefined {
  const {parent} = figure
  if (parent === false) return undefined
  if (parent !== undefined) return namedFigure(parent, index)
  if (figure.count.collection !== 'relationships') return undefined
  const kind = derived()
  if (kind === undefined) return undefined
  return index.get(figureKey('entities', kind))
}

/**
 * The figure a declared parent names: a collection and a kind (`relationships:precedes`, the form of `index`'s own
 * keys), else the entity kind, else the relationship kind.
 */
function namedFigure(parent: string, index: ReadonlyMap<string, number>): number | undefined {
  return index.get(parent) ?? index.get(figureKey('entities', parent)) ?? index.get(figureKey('relationships', parent))
}

/**
 * The entity kind a relationship kind's figure is a count of, by what its items reach at one end (`to`, then `from`),
 * in every revision the subject has:
 *
 * - counted by key (`distinct`), every counted item's key is the ID of the entity at that end, and every such entity is
 *   of one kind: the figure counts those entities;
 * - counted item by item, every item reaches a different entity at that end, every such entity is of one kind, and
 *   every entity at the other end is of a kind the summary shows no figure of: each item stands for the entity it
 *   reaches, as each arrow from a workflow's trigger (no figure of its own) stands for a job it starts.
 *
 * The kind must have a figure of its own (`shown`). A relationship between kinds the summary counts on both ends (needs
 * between jobs, foreign keys between tables) relates them, so it is no subset of either.
 */
function derivedParent<T>(revisions: readonly Revision[], figure: PlacedFigure<T>, shown: (kind: string) => boolean): string | undefined {
  for (const end of ['to', 'from'] as const) {
    const found = figure.distinct
      ? keyedEnd(revisions, figure.count.kind, figure.distinct, end)
      : itemEnd(revisions, figure.count.kind, end, shown)
    if (found !== undefined && shown(found)) return found
  }
  return undefined
}

/** The one kind of the entities whose IDs are a keyed kind's keys at `end`, when every counted item's key is its `end`. */
function keyedEnd(revisions: readonly Revision[], kind: string, distinct: SummaryKindCount['distinct'], end: End): string | undefined {
  let parent: string | undefined
  for (const revision of revisions) {
    for (const item of revision.relationships.get(kind) ?? []) {
      const key = distinct(item)
      if (key === undefined) continue
      const reached = revision.kinds.get(item[end])
      if (key !== item[end] || reached === undefined || (parent !== undefined && reached !== parent)) return undefined
      parent = reached
    }
  }
  return parent
}

/**
 * The one kind of the entities a kind's items reach at `end`, when each item reaches a different one and every entity
 * at the other end is of a kind without a figure.
 */
function itemEnd(revisions: readonly Revision[], kind: string, end: End, shown: (kind: string) => boolean): string | undefined {
  const other: End = end === 'to' ? 'from' : 'to'
  let parent: string | undefined
  for (const revision of revisions) {
    const reached = new Set<string>()
    for (const item of revision.relationships.get(kind) ?? []) {
      const at = revision.kinds.get(item[end])
      const away = revision.kinds.get(item[other])
      if (at === undefined || away === undefined || shown(away) || reached.has(item[end])) return undefined
      if (parent !== undefined && at !== parent) return undefined
      reached.add(item[end])
      parent = at
    }
  }
  return parent
}

/** The subject's revisions: its extraction, or both sides of its comparison. */
function revisionsOf(subject: SummarySubject): Revision[] {
  const extractions: Extraction[] = subject.mode === 'extraction' ? [subject.extraction] : [subject.before, subject.after]
  return extractions.map(extraction => {
    const relationships = new Map<string, Relationship[]>()
    for (const item of extraction.relationships) {
      const found = relationships.get(item.kind)
      if (found) found.push(item)
      else relationships.set(item.kind, [item])
    }
    return {relationships, kinds: new Map(extraction.entities.map(entity => [entity.id, entity.kind]))}
  })
}
