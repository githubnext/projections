// Which groups of identical changes can be drawn as one card (`foldIdenticalChanges`), and what each card stands for.
import {isScopeChange, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import type {Containment} from '../mass-fold/groups.js'
import {sides} from '../scope-parts.js'
import {changedKeys} from './delta.js'
import {cardFields} from './model.js'

/** The one value every item has, or undefined when they differ or there are none. */
export function only<T>(values: readonly T[]): T | undefined {
  const [first] = values
  return values.every(value => value === first) ? first : undefined
}

/** Whether an entity row holds another row the model draws, in either revision: its parts would have to go with it. */
export const holds = (tree: Containment, id: string) => sides.some(side => (tree.childrenOf[side].get(id) ?? []).length > 0)

/**
 * The container an entity row sits in, the same in every revision that has it (`''` at the top level); undefined when
 * it moved, as a card drawn for it could sit in only one of them.
 */
export function stableParent(tree: Containment, row: Pick<EntityChange<Entity>, 'id' | 'before' | 'after'>): string | undefined {
  const parents = sides.filter(side => row[side] !== undefined).map(side => tree.parentOf[side].get(row.id) ?? '')
  const [first = ''] = parents
  return parents.every(parent => parent === first) ? first : undefined
}

/** A group of entity changes, planned: undefined when its members aren't alike enough to draw as one card. */
export function entityPlan(model: ComparisonModel, rows: readonly EntityChange<Entity>[], tree: Containment) {
  const status = only(rows.map(row => row.status))
  const kind = only(rows.map(row => (row.after ?? row.before)?.kind))
  const parent = only(rows.map(row => stableParent(tree, row)))
  if (status === undefined || status === 'unchanged' || kind === undefined || parent === undefined) return undefined
  if (rows.some(row => holds(tree, row.id))) return undefined
  // The card holds the shared change in its own data: a change it couldn't hold so (to a label, or to a field the card
  // says something else in) is drawn on the members' own cards.
  const modified = status === 'modified'
  if (rows.some(row => changedKeys(row).some(key => (modified && !key.startsWith('data.')) || cardFields.has(key)))) return undefined
  // A relationship of a member that changed, its identity too (`isScopeChange`), is a change of its own, which the card
  // would take into its own links.
  const members = new Set(rows.map(row => row.id))
  const touches = (row: EntityChange<Relationship>) =>
    sides.some(side => {
      const item = row[side]
      return item !== undefined && [item.from, item.to].some(end => members.has(model.entityRow[side].get(end) ?? ''))
    })
  if (model.relationships.some(row => isScopeChange(row) && touches(row))) return undefined
  return {status, kind, memberKind: kind, parent, items: rows.map(row => row.id)}
}
