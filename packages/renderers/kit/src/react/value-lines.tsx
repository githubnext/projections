// A `ValueList`'s lines of prose (`layout="lines"`): which item is a reworded line, and how one is drawn.
import {statusLabels} from '../emphasis.js'
import {ProseDiff} from './prose-diff.js'
import {useHeldPane} from './shell/frame.js'
import {signs} from './value-mark.js'
import type {ValueListLayout} from './value-separator.js'

/** What `reworded` reads of a `ValueList` item. */
interface LineItem {
  change?: string | undefined
  was?: unknown
  label: unknown
}

/** Whether an item is a reworded line: in `layout="lines"`, modified, its old and new wording both text. */
export function reworded<T extends LineItem>(layout: ValueListLayout, item: T): item is T & {was: string; label: string} {
  return layout === 'lines' && item.change === 'modified' && typeof item.was === 'string' && typeof item.label === 'string'
}

/**
 * A reworded line: its change said in words and, with `sign`, a `~` in the modified hue (the sign alone takes the hue,
 * so the line around the word diff stays neutral), then a word diff of its two wordings (`ProseDiff`). A held pane
 * draws its own side's wording, with no sign.
 */
export function RewordedLine({
  was,
  label,
  sign,
  paint,
  emphasis,
}: {
  was: string
  label: string
  sign: boolean
  /** Paints the sign and the changed words in their hues; `false` says the change in the sign and words alone. */
  paint: boolean
  emphasis?: number
}) {
  const pane = useHeldPane()
  return (
    <>
      <span className="sr-only">{statusLabels.modified}: </span>
      {sign && !pane && (
        <span className="pk-value-sign" {...(paint ? {'data-change-hue': 'modified'} : {'data-paint': 'false'})} aria-hidden="true">
          {signs.modified}
        </span>
      )}
      <ProseDiff before={was} after={label} paint={paint} {...(emphasis !== undefined ? {emphasis} : {})} />
    </>
  )
}
