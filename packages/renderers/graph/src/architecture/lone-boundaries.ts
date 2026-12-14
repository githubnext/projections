// Boundaries round one member that already says their name: the architecture draws the member alone.
import {isChanged, moduleGroups, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {containersOf, unionGraph} from './union.js'

export interface LoneBoundaries {
  /** The model the architecture draws. */
  model: ComparisonModel
  /** Each lone boundary left out, and the member that stands for it. */
  lone: ReadonlyMap<string, string>
}

type Row = ComparisonModel['entities'][number] | ComparisonModel['relationships'][number]

/** The changes a row can share with its member: arriving or leaving with it. */
const sharedStatuses: ReadonlySet<string> = new Set(['added', 'removed'])

/**
 * Whether a boundary's row, or its containment's, changed in a way of its own, which its frame has to show: anything but
 * being added or removed with its member (a route group that arrives with its only route). A modified, renamed or moved
 * boundary, or one added round an unchanged member, keeps its frame.
 */
const changedAlone = (row: Row, member: Row) =>
  isChanged(row) && !(sharedStatuses.has(row.status) && row.status === member.status && !row.renamed)

/** The rows of the relationships that touch `id` in either revision. */
const touching = (model: ComparisonModel, id: string) =>
  model.relationships.filter(row =>
    (['before', 'after'] as const).some(side => {
      const relationship = row[side]
      const rows = model.entityRow[side]
      return relationship !== undefined && [relationship.from, relationship.to].some(end => (rows.get(end) ?? end) === id)
    }),
  )

/** Every label a row has, in either revision. */
const labels = (row: ComparisonModel['entities'][number]): string[] =>
  [row.before?.label, row.after?.label].filter((label): label is string => label !== undefined)

/**
 * The boundaries the architecture draws no frame round: a boundary of `kinds` that, in both revisions of `model` (what
 * is drawn: the Changes scope's items, or every one) together, holds exactly one member (a card, not another boundary)
 * whose label already says the boundary's (a route group `/api/orders` round only `POST /api/orders`), and that no other
 * boundary holds. Its frame would say only what its member says. The boundary is still in the data, with the same
 * identity, so a group that gains a second member is unchanged rather than added; it is framed as soon as either
 * revision draws that second member, so a frame never comes or goes as a comparison plays. Each maps to its member,
 * which stands for it when it is selected. A boundary whose own row or containment changed other than with its member
 * (see `changedAlone`) keeps its frame, so its change is drawn.
 */
export function loneBoundaries(model: ComparisonModel, kinds: readonly string[]): Map<string, string> {
  const union = unionGraph(model)
  const groups = moduleGroups(union.nodes, union.edges, kinds)
  const containers = containersOf(union.edges)
  const rows = new Map(model.entities.map(row => [row.id, row]))
  const lone = new Map<string, string>()
  for (const [boundary, members] of groups) {
    const [member] = members
    if (members.length !== 1 || member === undefined || groups.has(member) || containers.has(boundary)) continue
    const [around, within] = [rows.get(boundary), rows.get(member)]
    if (!around || !within || [around, ...touching(model, boundary)].some(row => changedAlone(row, within))) continue
    const names = labels(around)
    const said = labels(within)
    if (names.length && names.every(name => name !== '' && said.every(label => label.includes(name)))) lone.set(boundary, member)
  }
  return lone
}

/** `model` without its lone boundaries (see `loneBoundaries`) and the containment that drew them, and those boundaries. */
export function withoutLoneBoundaries(model: ComparisonModel, kinds: readonly string[]): LoneBoundaries {
  const lone = loneBoundaries(model, kinds)
  if (!lone.size) return {model, lone}
  const left = new Set([...lone.keys()].flatMap(id => touching(model, id)))
  return {
    model: {
      ...model,
      entities: model.entities.filter(row => !lone.has(row.id)),
      relationships: model.relationships.filter(row => !left.has(row)),
    },
    lone,
  }
}

/** The ID the architecture draws for `id`: a lone boundary's member, or `id` itself. */
export const standIn = (lone: ReadonlyMap<string, string>, id: string): string => lone.get(id) ?? id

/**
 * The lone boundaries each card stands for, which it presents to the host (`GraphCanvas`'s `aliases`): a filter, hover,
 * annotation or selection anchor naming the boundary finds its card.
 */
export function loneAliases(lone: ReadonlyMap<string, string>): (id: string) => readonly string[] | undefined {
  const by = new Map<string, string[]>()
  for (const [boundary, member] of lone) by.set(member, [...(by.get(member) ?? []), boundary])
  return id => by.get(id)
}
