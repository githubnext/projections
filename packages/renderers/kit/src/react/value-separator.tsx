// The separator between a `ValueList`'s inline items.
import type {ReactNode} from 'react'

/**
 * What follows an inline `ValueList` item but the last: a comma, a middle dot or nothing (`separator`), drawn in the
 * item, after its value, and kept on the value's last line (`pk-value-item`'s `white-space`), so it never sits alone on
 * a line.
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
    <span className="pk-value-separator" aria-hidden="true">
      {separator === 'comma' ? ',' : '\u00a0·'}
    </span>
  )
}

/**
 * Whether an item draws its separator inside its text (`BreakableText`'s `suffix`), so a last word set whole keeps it on
 * its line: an unchanged item whose value is text. Any other item draws it straight after its value, in the same box:
 * in its button when it is selectable, so the separator follows the value's last line, never the button's edge (a
 * button that wraps is as wide as its line).
 */
export function separatorInside(change: string, value: ReactNode): boolean {
  return change === 'unchanged' && typeof value === 'string'
}
