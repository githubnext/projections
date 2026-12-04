import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ModelStep} from '@githubnext/projections-renderer-kit'
import type {DependencyGraph} from './graph.js'
import {summaryOwner, transitiveEdgePrefix} from './kinds.js'

/** What the steps need to know about the collapsed graph. */
export interface Collapsed {
  visible: ReadonlySet<string>
  /** The shown row whose card counts a hidden row, in the revision it's in. */
  ownerOf: (id: string) => string | undefined
  /** Each summary card's owner and its card. */
  summaryOf: ReadonlyMap<string, string>
  summaries: readonly EntityChange<Entity>[]
  /** The hidden rows a summary card counts, in either revision. */
  membersOf: (card: string) => readonly string[]
}

/**
 * Steps with summary cards: each card arrives and leaves with its owner, in its step. A step's hidden packages are
 * dropped; when their owner changes in no step, its card (whose count they change) joins the first step that names one
 * of them. A card that changes only because a package moved to it from another card (its owner and packages unchanged)
 * joins the first step that adds or removes a relationship to one of its packages, else the last. Every card has one
 * step.
 */
export function withSummaries<S extends ModelStep>(sequence: readonly S[], graph: DependencyGraph, collapsed: Collapsed): S[] {
  const {visible, ownerOf, summaryOf, summaries, membersOf} = collapsed
  const owners = new Set(sequence.flatMap(step => step.entities.filter(id => summaryOf.has(id))))
  const counted = new Set<string>()
  const steps = sequence.map(step => {
    const stepOwners = step.entities.filter(id => summaryOf.has(id))
    const hidden = step.entities.filter(id => !visible.has(id) && graph.rows.has(id))
    if (!stepOwners.length && !hidden.length) return step
    const cards = new Set(stepOwners.flatMap(id => summaryOf.get(id) ?? []))
    for (const id of hidden) {
      const by = ownerOf(id) ?? ''
      const card = summaryOf.get(by)
      if (card === undefined || owners.has(by) || counted.has(card)) continue
      counted.add(card)
      cards.add(card)
    }
    return {
      ...step,
      entities: [...step.entities.filter(id => !hidden.includes(id)), ...[...cards].filter(id => !step.entities.includes(id))],
      relationships: [...step.relationships, ...stepOwners.map(id => `${transitiveEdgePrefix}${id}`)],
    }
  })
  if (!steps.length) return steps
  const placed = new Set(steps.flatMap(step => step.entities))
  for (const card of summaries) {
    if (card.status === 'unchanged' || placed.has(card.id) || owners.has(summaryOwner(card.id))) continue
    const members = new Set(membersOf(card.id))
    const into = new Set(graph.edges.filter(row => graph.endpoints(row).some(({to}) => members.has(to))).map(row => row.id))
    const index = steps.findIndex(step => step.relationships.some(id => into.has(id)))
    const at = index < 0 ? steps.length - 1 : index
    const step = steps[at]
    if (step) steps[at] = {...step, entities: [...step.entities, card.id]}
  }
  return steps
}
