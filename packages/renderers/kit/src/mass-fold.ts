// Mass changes: a dozen or more sibling items removed (or added) together, folded into one card that counts them
// ("48 tables removed") and opens in place, so a comparison that drops a whole schema stays one readable frame.
import {humanizeKind, isContainment} from '@githubnext/projections-renderer-sdk/presentation'
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel, ModelStep} from './model.js'
import {sides, type Side} from './scope-parts.js'

/**
 * The fewest sibling items removed (or added) together that fold into one card: twice a sibling block's
 * `blockMinimum`, two full lines of its tray, past which more cards add height without saying more than their count.
 * It is also where a stack of removed database tables alone outgrows a frame: on one schema, 48 removed tables drew a
 * frame 81,546 px tall, about 1,700 px a table, so a dozen pass the 20,000 px most hosts render.
 */
export const massFoldMinimum = 12

/** The ID prefix of the cards and links `foldMassChanges` adds. */
export const massFoldPrefix = 'pk-mass:'

/** Whether an item is a card or link `foldMassChanges` adds. */
export const isMassFold = (id: string) => id.startsWith(massFoldPrefix)

/** The statuses that fold: items that only one revision has. */
export type MassStatus = 'removed' | 'added'

/** One fold of sibling items removed or added together. */
export interface MassFold {
  /** The fold card's row ID (`massFoldPrefix`). */
  id: string
  status: MassStatus
  /** The folded items' kind, which the card takes. */
  kind: string
  /** The sibling entity rows it folds, in the model's order. */
  items: readonly string[]
  /**
   * Every row the card presents while closed: the siblings, the parts they contain and the relationships among them
   * or to them, for the card's `data-entity-aliases`.
   */
  presents: readonly string[]
  /** Whether it is open: its items drawn on their own, and the card the way to fold them again. */
  open: boolean
  /** The card's label: `48 tables removed`, or open, `Hide 48 removed tables`. */
  label: string
}

/** A model with its mass changes folded (`foldMassChanges`), and what each fold stands for. */
export interface MassFolded<X extends Extraction = Extraction> {
  model: ComparisonModel<X>
  /** Each fold, by its card's ID; empty when nothing folds (and `model` is the one passed). */
  folds: ReadonlyMap<string, MassFold>
  /** Each row a closed fold hides (entity or relationship), and the card or link drawn for it. */
  folded: ReadonlyMap<string, string>
  /** Each card and link a fold adds, and the rows it stands for: their step and emphasis are its. */
  stands: ReadonlyMap<string, readonly string[]>
}

/** How `foldMassChanges` folds. */
export interface MassFoldOptions {
  /** Folds the person opened, by card ID: their items are drawn, and the card stays as the way to fold them again. */
  open?: ReadonlySet<string>
  /** The fewest siblings that fold (`massFoldMinimum` by default). */
  minimum?: number
  /** A kind's words (the definition's noun); `humanizeKind` by default. */
  noun?: (kind: string) => SummaryNoun | undefined
  /** BCP 47 locale for the count (`en-US` by default). */
  locale?: string
}

/** The side that has an item of this status. */
const sideOf = (status: MassStatus): Side => (status === 'removed' ? 'before' : 'after')

/** A fold's card label: `48 tables removed`; open, `Hide 48 removed tables`. */
export function massFoldLabel(count: number, status: MassStatus, noun: SummaryNoun, open = false, locale = 'en-US'): string {
  const words = count === 1 ? noun.singular : noun.plural
  const number = count.toLocaleString(locale)
  return open ? `Hide ${number} ${status} ${words}` : `${number} ${words} ${status}`
}

/**
 * Folds every run of `minimum` or more sibling items removed together, or added together, into one card: items of
 * one kind with the same status in the same container (or at the top level, outside any) when the container itself
 * stays. The card takes their kind and status, so it is drawn in the removed (or added) style, and counts them with the
 * definition's noun (`48 tables removed`). It stands for the items, the parts they contain and the relationships among
 * them; a relationship from one of them to an item that stays is drawn once from the card, for each item, kind and
 * direction. Steps place the card and its links in the first step that changes what they stand for. A fold in `open`
 * draws its items, and its card stays, labeled `Hide 48 removed tables`, as the way to fold them again. A model with no
 * such run is returned as it is.
 */
export function foldMassChanges<X extends Extraction>(model: ComparisonModel<X>, options: MassFoldOptions = {}): MassFolded<X> {
  const none: MassFolded<X> = {model, folds: new Map(), folded: new Map(), stands: new Map()}
  if (model.mode !== 'comparison') return none
  const minimum = Math.max(2, options.minimum ?? massFoldMinimum)
  const open = options.open ?? new Set<string>()
  const rows = new Map(model.entities.map(row => [row.id, row]))
  // Each side's containment: what holds each entity row, and what each holds.
  const parentOf = {before: new Map<string, string>(), after: new Map<string, string>()}
  const childrenOf = {before: new Map<string, string[]>(), after: new Map<string, string[]>()}
  for (const side of sides) {
    const contains = isContainment(model[side])
    const rowOf = model.entityRow[side]
    for (const relationship of model[side].relationships) {
      if (!contains(relationship)) continue
      const parent = rowOf.get(relationship.from)
      const child = rowOf.get(relationship.to)
      if (parent === undefined || child === undefined || parent === child || parentOf[side].has(child)) continue
      parentOf[side].set(child, parent)
      childrenOf[side].set(parent, [...(childrenOf[side].get(parent) ?? []), child])
    }
  }
  // Siblings that only one revision has, by status, container and kind.
  const groups = new Map<string, {status: MassStatus; parent: string | undefined; kind: string; items: string[]}>()
  for (const row of model.entities) {
    if (row.status !== 'removed' && row.status !== 'added') continue
    const status = row.status
    const side = sideOf(status)
    const entity = row[side]
    if (!entity) continue
    const parent = parentOf[side].get(row.id)
    // A part of an item leaving (or arriving) with it goes with it.
    if (parent !== undefined && rows.get(parent)?.status === status) continue
    const key = `${status}\n${parent ?? ''}\n${entity.kind}`
    const group = groups.get(key) ?? {status, parent, kind: entity.kind, items: []}
    group.items.push(row.id)
    groups.set(key, group)
  }
  const folds = new Map<string, Omit<MassFold, 'presents'> & {presents: string[]}>()
  const hidden = new Map<string, string>()
  const addedRows: ComparisonModel<X>['entities'] = []
  const addedLinks: ComparisonModel<X>['relationships'] = []
  const stands = new Map<string, string[]>()
  // Each fold's container and the link that puts the card in it, which stands for the container holding each item.
  const holders = new Map<string, {parent: string; link: string}>()
  for (const {status, parent, kind, items} of groups.values()) {
    if (items.length < minimum) continue
    const side = sideOf(status)
    const id = `${massFoldPrefix}${status}:${kind}:${parent ?? ''}`
    const opened = open.has(id)
    // The items and every part they hold that leaves (or arrives) with them.
    const members: string[] = []
    const stack = items.toReversed()
    for (let item = stack.pop(); item !== undefined; item = stack.pop()) {
      members.push(item)
      for (const child of (childrenOf[side].get(item) ?? []).toReversed()) if (rows.get(child)?.status === status) stack.push(child)
    }
    if (!opened) for (const member of members) hidden.set(member, id)
    const noun = options.noun?.(kind) ?? humanizeKind(kind)
    const label = massFoldLabel(items.length, status, noun, opened, options.locale)
    folds.set(id, {id, status, kind, items, presents: members, open: opened, label})
    stands.set(id, items)
    const entity: X['entities'][number] = {id, kind, label, data: {count: items.length, ...(opened ? {open: true} : {})}}
    addedRows.push({id, [side]: entity, status, correspondence: 'exact'})
    const holder = parent === undefined ? undefined : rows.get(parent)?.[side]
    if (parent !== undefined && holder) {
      const link = `${id}:contains`
      const contains: X['relationships'][number] = {id: link, kind: 'contains', from: holder.id, to: id}
      addedLinks.push({id: link, [side]: contains, status, correspondence: 'exact'})
      stands.set(link, items)
      holders.set(id, {parent, link})
    }
  }
  if (!folds.size) return none
  // Relationships to a hidden item: among one fold's items, the card presents them; to an item that stays, one link
  // from the card for each other end, kind and direction stands for them all.
  const kept: ComparisonModel<X>['relationships'] = []
  const merged = new Map<
    string,
    {sides: Set<Side>; rows: string[]; ends: Partial<Record<Side, {kind: string; from: string; to: string}>>}
  >()
  const containment = {before: isContainment(model.before), after: isContainment(model.after)}
  const hiddenEntities = new Map(hidden)
  const present = (fold: string, row: string) => {
    const presents = folds.get(fold)?.presents
    if (presents && !presents.includes(row)) presents.push(row)
  }
  for (const row of model.relationships) {
    const touched = sides.flatMap(side => {
      const item = row[side]
      return item && [item.from, item.to].some(end => hiddenEntities.has(model.entityRow[side].get(end) ?? '')) ? [{side, item}] : []
    })
    if (!touched.length) {
      kept.push(row)
      continue
    }
    for (const {side, item} of touched) {
      const fromRow = model.entityRow[side].get(item.from) ?? ''
      const toRow = model.entityRow[side].get(item.to) ?? ''
      const from = hiddenEntities.get(fromRow)
      const to = hiddenEntities.get(toRow)
      if (from !== undefined && from === to) {
        hidden.set(row.id, from)
        present(from, row.id)
        continue
      }
      const holder = to === undefined ? undefined : holders.get(to)
      if (to !== undefined && holder && from === undefined && fromRow === holder.parent && containment[side](item)) {
        hidden.set(row.id, holder.link)
        present(to, row.id)
        continue
      }
      const fromEnd = from ?? item.from
      const toEnd = to ?? item.to
      const id = `${massFoldPrefix}link:${item.kind}:${fromEnd}->${toEnd}`
      const link = merged.get(id) ?? {sides: new Set<Side>(), rows: [], ends: {}}
      link.sides.add(side)
      if (!link.rows.includes(row.id)) link.rows.push(row.id)
      link.ends[side] = {kind: item.kind, from: fromEnd, to: toEnd}
      merged.set(id, link)
      hidden.set(row.id, id)
      present(from ?? to ?? '', row.id)
    }
  }
  for (const [id, link] of merged) {
    const both = link.sides.size === 2
    const status = both ? 'modified' : link.sides.has('before') ? 'removed' : 'added'
    const ends = Object.fromEntries(Object.entries(link.ends).map(([side, end]) => [side, {id, ...end}]))
    addedLinks.push({id, ...ends, status, correspondence: 'exact'})
    stands.set(id, link.rows)
  }
  const entities = [...model.entities.filter(row => !hidden.has(row.id)), ...addedRows]
  const relationships = [...kept, ...addedLinks]
  const extraction = (side: Side): X => {
    const items = <T extends {id: string}>(list: readonly Partial<Record<Side, T>>[]) => list.flatMap(row => (row[side] ? [row[side]] : []))
    return {...model[side], entities: items(entities), relationships: items(relationships)}
  }
  const entityRow = (side: Side) =>
    new Map([
      ...[...model.entityRow[side]].filter(([, row]) => !hidden.has(row)),
      ...addedRows.filter(row => row[side]).map(row => [row.id, row.id] as const),
    ])
  const result = {
    ...model,
    before: extraction('before'),
    after: extraction('after'),
    entities,
    relationships,
    entityRow: {before: entityRow('before'), after: entityRow('after')},
  }
  const folding = {folds, folded: hidden, stands}
  return {
    model: {
      ...result,
      steps: foldMassSteps(model.steps, folding),
      ...(model.reverseSteps ? {reverseSteps: foldMassSteps(model.reverseSteps, folding)} : {}),
    },
    ...folding,
  }
}

/**
 * Steps (a model's, or a schedule) with a fold's cards and links in place of what they stand for: each in the first
 * step that changes any of it, and in no other. A step left with nothing keeps its place, so timing doesn't move.
 */
export function foldMassSteps<S extends ModelStep>(steps: readonly S[], folding: Pick<MassFolded, 'folds' | 'folded' | 'stands'>): S[] {
  if (!folding.stands.size) return [...steps]
  const placed = new Set<string>()
  const standsFor = new Map<string, string[]>()
  for (const [id, rows] of folding.stands) for (const row of rows) standsFor.set(row, [...(standsFor.get(row) ?? []), id])
  const isEntity = (id: string) => folding.folds.has(id)
  return steps.map(step => {
    const added: string[] = []
    for (const id of [...step.entities, ...step.relationships]) {
      for (const fold of standsFor.get(id) ?? []) {
        if (placed.has(fold)) continue
        placed.add(fold)
        added.push(fold)
      }
    }
    const keep = (id: string) => !folding.folded.has(id)
    return {
      ...step,
      entities: [...step.entities.filter(keep), ...added.filter(isEntity)],
      relationships: [...step.relationships.filter(keep), ...added.filter(id => !isEntity(id))],
    }
  })
}
