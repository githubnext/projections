// The separator between a `ValueList`'s inline items.
import type {ReactNode} from 'react'
import {contextAttribute} from '@githubnext/projections-renderer-sdk/presentation'

/**
 * What follows an inline `ValueList` item but the last: a comma, a middle dot or nothing (`separator`), drawn in the
 * item, after its value, and kept on the value's last line (`pk-value-item`'s `white-space`), so it never sits alone on
 * a line. It is punctuation between items, not part of the item it follows, which may be last in another revision, so
 * it is marked as context (`contextAttribute`) and checks that compare an item across revisions leave it out.
 */
export function ValueSeparator({
  layout,
  separator,
  last,
}: {
  layout: 'inline' | 'stack'
  separator: 'comma' | 'dot' | 'none'
  last: boolean
}) {
  if (layout !== 'inline' || separator === 'none' || last) return null
  return (
    <span className="pk-value-separator" aria-hidden="true" {...{[contextAttribute]: ''}}>
      {separator === 'comma' ? ',' : '\u00a0·'}
    </span>
  )
}

/**
 * Whether an item draws its separator inside the text it ends with (`BreakableText`'s `suffix`), so a last word set
 * whole keeps it on its line, cut short to leave it room: an item that ends in text (`last`, a modified item's new
 * value) and doesn't leave. A removed item's text is struck through, and its separator isn't, so it follows the item's
 * mark; any other item's follows its value, in the same box (in its button when it is selectable), never the edge of a
 * box as wide as the line.
 */
export function separatorInside(change: string, last: ReactNode): boolean {
  return change !== 'removed' && typeof last === 'string'
}
