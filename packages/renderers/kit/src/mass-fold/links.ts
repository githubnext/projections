// Folding mass changes: the relationships to what folds.
import {isContainment} from '@githubnext/projections-renderer-sdk/presentation'
import type {Extraction, Relationship} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import {sides, type Side} from '../scope-parts.js'
import {massFoldPrefix} from './model.js'
import type {Folding} from './groups.js'
import {presenceStatus} from '../policy/presence.js'
import {sameValue} from '../diff/fields.js'

/**
 * The relationships that stay, with the folds' links added to `folding`: a relationship among one fold's items is the
 * card's, its container holding an item is the card's own containment, and one to an item that stays is drawn once
 * from the card for each other end, kind and direction, its ID led by `prefix`. A link in both revisions takes the status
 * of the rows it stands for when they share one; else, and in one revision only, the status of the revisions it is in.
 * With `shared`, a link keeps, in each revision, the label and `data` fields every relationship it stands for has
 * alike there (`sharedContent`), so a change they share is drawn on it.
 */
export function foldRelationships<X extends Extraction, F extends {presents: string[]}>(
  model: ComparisonModel<X>,
  folding: Folding<X, F>,
  prefix = massFoldPrefix,
  shared = false,
): ComparisonModel<X>['relationships'] {
  const kept: ComparisonModel<X>['relationships'] = []
  const merged = new Map<
    string,
    {rows: string[]; ends: Partial<Record<Side, {kind: string; from: string; to: string}>>; items: Record<Side, Relationship[]>}
  >()
  const containment = {before: isContainment(model.before), after: isContainment(model.after)}
  const hiddenEntities = new Map(folding.hidden)
  const present = (fold: string, row: string) => {
    const presents = folding.folds.get(fold)?.presents
    if (presents && !presents.includes(row)) presents.push(row)
  }
  for (const row of model.relationships) {
    const touched = sides.flatMap(side => {
      const item = row[side]
      return item && [item.from, item.to].some(end => hiddenEntities.has(model.entityRow[side].get(end) ?? '')) ? [{side, item}] : []
    })
    if (!touched.length) kept.push(row)
    // A revision whose ends all stay keeps the row, with that revision alone (a relationship rewired from a folded
    // item to one that stays is still drawn where it now goes); the folded revision goes to the fold.
    const untouched = sides.filter(side => row[side] && !touched.some(each => each.side === side))
    const [stays] = untouched
    if (touched.length && stays) {
      kept.push({
        id: row.id,
        [stays]: row[stays],
        status: stays === 'after' ? 'added' : 'removed',
        correspondence: row.correspondence ?? 'exact',
      })
    }
    for (const {side, item} of touched) {
      const fromRow = model.entityRow[side].get(item.from) ?? ''
      const from = hiddenEntities.get(fromRow)
      const to = hiddenEntities.get(model.entityRow[side].get(item.to) ?? '')
      const holder = to === undefined ? undefined : folding.holders.get(to)
      // The fold's own link: a link inside one fold is that fold's; one from a fold's parent into it is the holder's.
      const ownLink = () => {
        if (from !== undefined && from === to) return from
        return holder && from === undefined && fromRow === holder.parent && containment[side](item) ? holder.link : undefined
      }
      const own = ownLink()
      const id = own ?? `${prefix}link:${item.kind}:${from ?? item.from}->${to ?? item.to}`
      // A row still drawn on its own is no alias of the fold.
      if (!untouched.length) {
        folding.hidden.set(row.id, id)
        present(from ?? to ?? '', row.id)
      }
      if (own !== undefined) continue
      const link = merged.get(id) ?? {rows: [], ends: {}, items: {before: [], after: []}}
      if (!link.rows.includes(row.id)) link.rows.push(row.id)
      link.ends[side] = {kind: item.kind, from: from ?? item.from, to: to ?? item.to}
      link.items[side].push(item)
      merged.set(id, link)
    }
  }
  const statusOf = new Map(model.relationships.map(row => [row.id, row.status]))
  for (const [id, {rows, ends, items: standing}] of merged) {
    const statuses = new Set(rows.map(row => statusOf.get(row)))
    const [only] = statuses
    const both = ends.before !== undefined && ends.after !== undefined
    const presence = presenceStatus(ends.before !== undefined, ends.after !== undefined, true)
    const status = both && statuses.size === 1 && only !== undefined ? only : presence
    const items = Object.fromEntries(
      sides.flatMap(side => {
        const end = ends[side]
        return end ? [[side, {...(shared ? sharedContent(standing[side]) : {}), id, ...end}]] : []
      }),
    )
    folding.links.push({id, ...items, status, correspondence: 'exact'})
    folding.stands.set(id, rows)
  }
  return kept
}

/**
 * The label, confidence and `data` fields every relationship has alike, for a link standing for them all; nothing they
 * differ in.
 */
function sharedContent(items: readonly Relationship[]): Pick<Relationship, 'label' | 'confidence' | 'data'> {
  const [first, ...rest] = items
  if (!first) return {}
  const data = Object.fromEntries(
    Object.entries(first.data ?? {}).filter(([key, value]) => rest.every(item => sameValue(item.data?.[key], value))),
  )
  const label = first.label !== undefined && rest.every(item => item.label === first.label) ? {label: first.label} : {}
  const confidence =
    first.confidence !== undefined && rest.every(item => item.confidence === first.confidence) ? {confidence: first.confidence} : {}
  return {...label, ...confidence, ...(Object.keys(data).length ? {data} : {})}
}
