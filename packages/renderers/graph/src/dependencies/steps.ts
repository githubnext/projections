import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {compareIds, type ModelStep} from '@githubnext/projections-renderer-kit'
import type {DependencyGraph} from './graph.js'
import {summaryOwner, transitiveEdgePrefix} from './kinds.js'

/** What the steps need to know about the collapsed graph. */
export interface Collapsed {
  visible: ReadonlySet<string>
  /** Each summary card's owner and its card. */
  summaryOf: ReadonlyMap<string, string>
  summaries: readonly EntityChange<Entity>[]
  /** The hidden rows a summary card counts, in either revision. */
  membersOf: (card: string) => readonly string[]
  /** Each folded changed package and the card that presents it. */
  presented: ReadonlyMap<string, string>
  /** Unchanged cards marked modified because they present a changed package. */
  marked: ReadonlySet<string>
}

/**
 * Steps with summary cards, each card and its edge in one step: its owner's, when a step changes the owner. Otherwise
 * a card that changes (its packages change, or a package moves to it from another card) joins the step of the change
 * that causes it: of the hidden packages it counts that a step names, the first by ID, else of the relationships into
 * its packages that a step changes, the first by ID. Choosing by ID, not by step order, puts it with the same change
 * in a comparison and its reverse. A step's hidden packages are dropped: their cards stand for them.
 */
export function withSummaries<S extends ModelStep>(sequence: readonly S[], graph: DependencyGraph, collapsed: Collapsed): S[] {
  const {visible, summaryOf, summaries, membersOf, presented, marked} = collapsed
  const owners = new Set(sequence.flatMap(step => step.entities.filter(id => summaryOf.has(id))))
  const stepOf = new Map<string, number>()
  sequence.forEach((step, index) => {
    for (const id of [...step.entities, ...step.relationships]) if (!stepOf.has(id)) stepOf.set(id, index)
  })
  const placed = new Map<number, string[]>()
  for (const card of summaries) {
    const owner = summaryOwner(card.id)
    if (owners.has(owner)) continue
    const members = membersOf(card.id)
    const named = members.filter(id => stepOf.has(id)).toSorted(compareIds)
    const into =
      card.status === 'unchanged'
        ? []
        : graph.edges
            .filter(row => stepOf.has(row.id) && graph.endpoints(row).some(({to}) => members.includes(to)))
            .map(row => row.id)
            .toSorted(compareIds)
    const index = stepOf.get(named[0] ?? into[0] ?? '')
    if (index !== undefined) placed.set(index, [...(placed.get(index) ?? []), owner])
  }
  // A marked card joins the step of the first changed package it presents, by ID.
  const marks = new Map<number, string[]>()
  for (const card of marked) {
    const first = [...presented]
      .filter(([id, by]) => by === card && stepOf.has(id))
      .map(([id]) => id)
      .toSorted(compareIds)[0]
    const index = stepOf.get(first ?? '')
    if (index !== undefined) marks.set(index, [...(marks.get(index) ?? []), card])
  }
  return sequence.map((step, index) => {
    const stepOwners = [...step.entities.filter(id => summaryOf.has(id)), ...(placed.get(index) ?? [])]
    const stepMarks = (marks.get(index) ?? []).filter(id => !step.entities.includes(id))
    const hidden = step.entities.filter(id => !visible.has(id) && graph.rows.has(id))
    if (!stepOwners.length && !hidden.length && !stepMarks.length) return step
    const cards = stepOwners.flatMap(id => summaryOf.get(id) ?? [])
    return {
      ...step,
      entities: [...step.entities.filter(id => !hidden.includes(id)), ...stepMarks, ...cards.filter(id => !step.entities.includes(id))],
      relationships: [...step.relationships, ...stepOwners.map(id => `${transitiveEdgePrefix}${id}`)],
    }
  })
}
