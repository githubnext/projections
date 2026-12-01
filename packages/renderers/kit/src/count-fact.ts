import type {SummaryFactItem, SummaryFactTone, SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'

/** A comparison row as `countFact` reads it: its ID and either revision's item. */
export interface CountedRow<T> {
  /** The row's ID, which a figure filters by. */
  id: string
  /** The item in Before, if it has one. */
  before?: T | undefined
  /** The item in After, if it has one. */
  after?: T | undefined
}

/** What `countFact` counts and how the summary bar words it. */
export interface CountFactOptions<T> {
  /** The fact's stable ID, distinct among the summary's facts. */
  id: string
  /** The figure's words. */
  noun: SummaryNoun
  /**
   * The key an item is counted by, so several items with one key count once (tools by name, say); `undefined` leaves
   * the item out. By default each row counts once, by its ID, in each revision it has.
   */
  key?: (item: T, row: CountedRow<T>) => string | undefined
  /** One sentence of context, the figure's tooltip. */
  description?: string
  /** A theme icon's name, without its `icon-` prefix. */
  icon?: string
  /** The figure's color while it counts anything; neutral by default. */
  tone?: SummaryFactTone
}

/**
 * A count for the host's summary bar (`SummaryFactItem`), the same at every progress: the distinct keys on After,
 * with what the comparison added (keys After has and Before hasn't) and removed (the other way round). Its `ids` are
 * the After items counted (their own IDs, which the host's filter matches, not the rows' presentation IDs), so
 * activating the figure filters to them. Pass `model.entities` (or any rows with
 * `before` and `after`); one extraction has no additions or removals.
 */
export function countFact<T extends {id: string}>(rows: Iterable<CountedRow<T>>, options: CountFactOptions<T>): SummaryFactItem {
  const keyOf = options.key ?? ((_item: T, row: CountedRow<T>) => row.id)
  const before = new Set<string>()
  const after = new Set<string>()
  const ids: string[] = []
  for (const row of rows) {
    const was = row.before === undefined ? undefined : keyOf(row.before, row)
    const now = row.after === undefined ? undefined : keyOf(row.after, row)
    if (was !== undefined) before.add(was)
    if (now !== undefined && row.after !== undefined) {
      after.add(now)
      ids.push(row.after.id)
    }
  }
  const added = [...after].filter(key => !before.has(key)).length
  const removed = [...before].filter(key => !after.has(key)).length
  return {
    type: 'fact',
    id: options.id,
    count: after.size,
    noun: options.noun,
    ...(options.icon === undefined ? {} : {icon: options.icon}),
    ...(options.tone !== undefined && options.tone !== 'neutral' && after.size > 0 ? {tone: options.tone} : {}),
    ...(ids.length ? {ids} : {}),
    ...(added ? {added} : {}),
    ...(removed ? {removed} : {}),
    ...(options.description === undefined ? {} : {description: options.description}),
  }
}
