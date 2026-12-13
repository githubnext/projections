// The value transition rule: how a diff card sets a changed value, `old → new`.
import type {DiffCardSpan} from './metrics.js'

/** What separates a transition's old value from its new one. */
export const transitionArrow = ' → '

/** A value's transition as one line of text: `8.0.2 → 9.0.0`. */
export function transitionText(before: string, after: string): string {
  return `${before}${transitionArrow}${after}`
}

/**
 * The value transition rule: a changed value, `old → new`, is one unit. A diff card sizes itself for the whole
 * transition beside its kind (see `diffCardText`), and sets it on one line wherever it fits `room` characters: beside
 * the kind, else on a line of its own, never broken at the arrow. Only a transition longer than a whole line of the
 * card wraps, its old value's lines and then its new value's after the arrow. A field's change is measured the same way
 * (`fieldValueLength`).
 */
export function transitionOnOneLine(before: string, after: string, room: number): boolean {
  return transitionText(before, after).length <= room
}

/** A change on one line: the old value struck, an arrow, then the new value. */
export const inlineChange = (before: string, after: string): DiffCardSpan[] => [
  {text: before, tone: 'was'},
  {text: transitionArrow, tone: 'arrow'},
  {text: after, tone: 'now'},
]
