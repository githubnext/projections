// A value that changed in place, as text (`ValueText`, `ValueChange variant="text"`).
import type {ReactNode} from 'react'
import {changedValue} from '@githubnext/projections-renderer-sdk/presentation'
import {statusLabels} from '../emphasis.js'
import {breakable} from './breakable.js'
import {paneValue, present} from './pane-value.js'
import {Replacement} from './replacement.js'
import {useHeldPane} from './shell/frame.js'
import {changePaint} from './value-mark.js'

/** A changed value's text: a word too long for its line breaks at its punctuation rather than being cut. */
const whole = {cut: false} as const

/**
 * A value that changed in place, as text: the old one struck through in the removed hue, an arrow, then the new one
 * in the added hue, with no pills: a `Replacement` in text, on one line where both fit, else the new value on a line
 * of its own under the old, after the arrow turned down (↳). `ValueChange variant="text"` is this. A held pane shows
 * only its side's value, in its change's hue (modified when both sides have one), struck through nowhere. A text value
 * wraps only between its words (`BreakableText`), and a word longer than its line breaks at its punctuation rather
 * than being cut, so no change in it is hidden.
 */
export function ValueText({
  before,
  after,
  className,
  paint = true,
}: {
  before?: ReactNode
  after?: ReactNode
  className?: string
  /** Paints the change in its hues (the default); `false` says it in words and the strike alone (`changePaint`). */
  paint?: boolean
}) {
  const has = present
  const pane = useHeldPane()
  if (pane) {
    const shown = paneValue(before, after, pane)
    if (!shown) return null
    return (
      <span className={className ? `pk-value-change ${className}` : 'pk-value-change'} data-variant="text">
        <span className="pk-value-mark" {...changePaint(shown.change, paint)}>
          <span className="sr-only">{statusLabels[shown.change]}: </span>
          {breakable(shown.value, whole)}
        </span>
      </span>
    )
  }
  const removed = has(before) && (
    <del className="pk-value-mark" {...changePaint('removed', paint)}>
      <span className="sr-only">was </span>
      {breakable(before, whole)}
    </del>
  )
  const added = has(after) && (
    <ins className="pk-value-mark" {...changePaint('added', paint)}>
      <span className="sr-only">{has(before) ? ', now ' : 'now '}</span>
      {breakable(after, whole)}
    </ins>
  )
  const classes = className ? `pk-value-change ${className}` : 'pk-value-change'
  // Both values: a replacement in text, `old → new` where they fit and the new one under the old (↳) where not.
  if (removed !== false && added !== false) {
    return <Replacement text className={classes} attributes={{'data-variant': 'text', ...changedValue}} was={removed} now={added} />
  }
  return (
    <span className={classes} data-variant="text" {...changedValue}>
      {removed}
      {added}
    </span>
  )
}
