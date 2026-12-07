// Whose change a diff card's line shows, when it isn't the card's own (see `FieldLine.of`).
import type {FieldLine} from '../diff/lines.js'
import type {DiffCardLine} from './metrics.js'

/** Marks lines about another item (a relationship into the card) with whose change they show (`FieldLine.of`). */
export function markOf(lines: readonly DiffCardLine[], of: readonly string[] | undefined): void {
  if (of === undefined || of.length === 0) return
  for (const line of lines) line.of = of
}

/**
 * The field lines a card draws, in order: at most `limit` of each item's (the card's own, then each relationship's,
 * `FieldLine.of`), each item's followed by how many more of its changes there are, so one item's changes never crowd out
 * another's.
 */
export function shownFields(fields: readonly FieldLine[], limit: number): ({field: FieldLine} | {more: number})[] {
  const groups = new Map<string, FieldLine[]>()
  for (const field of fields) {
    const key = field.of?.join('\u0000') ?? ''
    groups.set(key, [...(groups.get(key) ?? []), field])
  }
  return [...groups.values()].flatMap(group => [
    ...group.slice(0, limit).map(field => ({field})),
    ...(group.length > limit ? [{more: group.length - limit}] : []),
  ])
}
