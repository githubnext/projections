// Whose change a diff card's line shows, when it isn't the card's own (see `FieldLine.of`).
import type {DiffCardLine} from './metrics.js'

/** Marks lines about another item (a relationship into the card) with whose change they show (`FieldLine.of`). */
export function markOf(lines: readonly DiffCardLine[], of: readonly string[] | undefined): void {
  if (of === undefined || of.length === 0) return
  for (const line of lines) line.of = of
}
