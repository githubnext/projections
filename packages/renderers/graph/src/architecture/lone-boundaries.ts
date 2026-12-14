// Boundaries round one member that already says their name: the architecture draws the member alone.
import {moduleGroups, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {containersOf, unionGraph} from './union.js'

export interface LoneBoundaries {
  /** The model the architecture draws. */
  model: ComparisonModel
  /** Each lone boundary left out, and the member that stands for it. */
  lone: ReadonlyMap<string, string>
}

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
 * which stands for it when it is selected.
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
    if (!around || !within) continue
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
  const touches = (row: ComparisonModel['relationships'][number]) =>
    (['before', 'after'] as const).some(side => {
      const relationship = row[side]
      const rows = model.entityRow[side]
      return relationship !== undefined && [relationship.from, relationship.to].some(id => lone.has(rows.get(id) ?? id))
    })
  return {
    model: {
      ...model,
      entities: model.entities.filter(row => !lone.has(row.id)),
      relationships: model.relationships.filter(row => !touches(row)),
    },
    lone,
  }
}

/** The ID the architecture draws for `id`: a lone boundary's member, or `id` itself. */
export const standIn = (lone: ReadonlyMap<string, string>, id: string): string => lone.get(id) ?? id
