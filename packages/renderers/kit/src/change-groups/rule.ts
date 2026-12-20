// The kit's default rule for which changes are identical (`identicalChangeGroups`): structural, never by text.
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import {delta} from './delta.js'
import {BucketQueue} from './heap.js'
import {stableParent} from './plans.js'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from '../model.js'
import {containmentOf} from '../mass-fold/groups.js'
import {isMassFold} from '../mass-fold/model.js'
import {isNeighbourGroup} from '../scope-neighbourhood.js'
import {identicalGroupMinimum, identicalGroupPrefix, isIdenticalGroup, type ChangeGroup, type IdenticalGroupOptions} from './model.js'

/**
 * Whether a row's change can group: a change of its own (added, removed or modified), the same item on both sides (a
 * rename is a change of its own name, never shared), and drawn for itself rather than added by a fold or the Changes
 * scope.
 */
function groupable(row: EntityChange<Entity> | EntityChange<Relationship>): boolean {
  if (row.status === 'unchanged' || row.renamed === true) return false
  if (row.correspondence !== undefined && row.correspondence !== 'exact' && row.correspondence !== 'none') return false
  return !isMassFold(row.id) && !isNeighbourGroup(row.id) && !isIdenticalGroup(row.id)
}

/** A relationship row's ends as the model's entity rows, the same in every revision that has it; undefined otherwise. */
function endsOf(model: ComparisonModel, row: EntityChange<Relationship>): {from: string; to: string} | undefined {
  const found = (['before', 'after'] as const).flatMap(side => {
    const item = row[side]
    if (!item) return []
    const from = model.entityRow[side].get(item.from)
    const to = model.entityRow[side].get(item.to)
    return [from === undefined || to === undefined ? undefined : {from, to}]
  })
  // An end the model draws no row for leaves the relationship with no ends to group by.
  const resolved = found.filter(ends => ends !== undefined)
  const [first] = resolved
  if (!first || resolved.length < found.length) return undefined
  return resolved.every(ends => ends.from === first.from && ends.to === first.to) ? first : undefined
}

/**
 * Which changes a person reads as one (`ChangeGroup`): the comparison's own groups (`ComparisonModel.groups`, which
 * win), else, for a comparison written before groups, the kit's rule, the same as the default comparator's
 * (`packages/comparators/default/src/groups.rs`). It is structural, never by text similarity:
 *
 * - An entity's change groups with others of the same status, kind and container whose delta is the same: each field
 *   that changed (its own and each `data` field), with the same value before and after. An added or removed entity's
 *   delta is all it holds, its label included, so only identical ones group.
 * - A relationship's change groups with others of the same status and delta (its kind and data) that share one end,
 *   the same item, while their other ends are items of one kind: the same middleware call added to 40 routes is one
 *   group, while a call to another middleware, or a timeout moved from another value, stays a change of its own. Where
 *   a change could join either way, the larger group takes it.
 *
 * Renamed items, and the cards and links that folds and the Changes scope add, never group. Groups take `minimum`
 * (`identicalGroupMinimum`) or more members, larger groups first, then by their key, so the same model always gives
 * the same groups. A single extraction has none.
 */
export function identicalChangeGroups(model: ComparisonModel, options: IdenticalGroupOptions = {}): ChangeGroup[] {
  if (model.groups) return carried(model, model.groups)
  if (model.mode !== 'comparison') return []
  const minimum = Math.max(2, options.minimum ?? identicalGroupMinimum)
  const tree = containmentOf(model)
  const kindOf = new Map(model.entities.map(row => [row.id, (row.after ?? row.before)?.kind ?? '']))
  const buckets = new Map<string, string[]>()
  const add = (key: string, id: string) => {
    const bucket = buckets.get(key)
    if (bucket) bucket.push(id)
    else buckets.set(key, [id])
  }
  for (const row of model.entities) {
    if (!groupable(row)) continue
    // An item that moved between containers is a change of its own, never one it shares.
    const parent = stableParent(tree, row)
    if (parent === undefined) continue
    add(['entity', row.status, kindOf.get(row.id) ?? '', parent, delta(row)].join('\n'), row.id)
  }
  for (const row of model.relationships) {
    if (!groupable(row)) continue
    const ends = endsOf(model, row)
    if (!ends) continue
    // Its kind too: a change to its data says nothing of its kind, and a `reads` and a `writes` are different changes.
    const shared = ['relationship', row.status, (row.after ?? row.before)?.kind ?? '', delta(row)]
    add([...shared, 'to', ends.to, kindOf.get(ends.from) ?? ''].join('\n'), row.id)
    add([...shared, 'from', ends.from, kindOf.get(ends.to) ?? ''].join('\n'), row.id)
  }
  return largestFirst(buckets, minimum)
}

/**
 * Groups from `buckets` of `minimum` or more, larger first, then by key, each change in at most one. A bucket whose
 * changes another group took is queued again at the size it has left, so each is read again only when it shrinks.
 */
function largestFirst(buckets: ReadonlyMap<string, readonly string[]>, minimum: number): ChangeGroup[] {
  const taken = new Set<string>()
  const groups: ChangeGroup[] = []
  const queue = new BucketQueue()
  for (const [key, changes] of buckets) if (changes.length >= minimum) queue.push({key, size: changes.length})
  for (let next = queue.pop(); next; next = queue.pop()) {
    const changes = (buckets.get(next.key) ?? []).filter(id => !taken.has(id))
    const [first] = changes
    if (changes.length < next.size) {
      if (changes.length >= minimum) queue.push({key: next.key, size: changes.length})
    } else if (first !== undefined) {
      groups.push({id: `${identicalGroupPrefix}${first}`, changes})
      for (const id of changes) taken.add(id)
    }
  }
  return groups
}

/** A comparison's own groups, each kept to the members the model draws, and only while it has two or more. */
function carried(model: ComparisonModel, groups: readonly ChangeGroup[]): ChangeGroup[] {
  const rows = new Set([...model.entities, ...model.relationships].map(row => row.id))
  return groups.flatMap(group => {
    const changes = group.changes.filter(id => rows.has(id))
    return changes.length >= 2 ? [{...group, changes}] : []
  })
}
