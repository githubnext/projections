// The separator between a `ValueList`'s inline items.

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
      {separator === 'comma' ? ',' : ' ·'}
    </span>
  )
}
