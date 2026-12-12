// A change's arrow (`ChangeArrow`) and a replacement laid out with it (`Replacement`): an old value, an arrow, then the
// new value, on one line where they fit (→), else the new value under the old one, set in, after an arrow that turns
// down then across (↳). Which, the kit reads from the page (`layoutFit`), never from the text.
import {isValidElement, type ReactNode} from 'react'
import {changeArrowGlyph, changeArrowPaths} from '../change-arrow.js'
import {layoutFit} from './layout-fit.js'

/** Where a replacement whose new value is drawn under its old one is marked, so its arrow turns down (`auto`). */
export const wrappedReplacementAttribute = 'data-pk-wrapped'

/**
 * How a `ChangeArrow` points: `across` (→) to a value beside it, `down` (↳) to a value on the line under another, or
 * `auto`, whichever its `Replacement` measures: across where both values fit on a line, down where the new one wraps.
 */
export type ChangeArrowLayout = 'across' | 'down' | 'auto'

const {width, height, centre} = changeArrowGlyph
const paths = changeArrowPaths(0, centre)

/**
 * The arrow of a change, from an old value to its new one: the kit's own glyph, one arrowhead for every layout. Put it
 * in a flex box with only the value it points at (a pill, or a mark in text), as `Replacement` does: it stretches to
 * that box, which is the value's height, and centres its shaft on it, on a whole pixel. In a row with other values, a
 * taller one would set its height: hold the arrow and its value in a box of their own. Pointing `down` (↳), its stem rises from that centre to
 * the top of the box, then turns across through a rounded corner (`--pk-change-arrow-corner`, half the pill's radius)
 * into the same shaft and head, its box widened by `--pk-change-arrow-indent` (the pill's radius, `radius-sm`, by
 * default) and the stem standing at that: start the row where the value above starts, and the stem stands where that
 * value's bottom edge turns straight, as a `Replacement` stands it. The arrow is decoration, hidden from assistive technology: say the change in the values' words
 * ("was …, now …").
 */
export function ChangeArrow({layout = 'auto', className}: {layout?: ChangeArrowLayout; className?: string}) {
  return (
    <span
      className={className ? `pk-change-arrow pk-value-arrow ${className}` : 'pk-change-arrow pk-value-arrow'}
      data-layout={layout}
      aria-hidden="true"
    >
      <span className="pk-change-arrow-stem" />
      <svg className="pk-change-arrow-glyph" width={width} height={height} viewBox={`0 0 ${width} ${height}`} focusable="false">
        <path className="pk-change-arrow-shaft" d={paths.shaft} />
        <path className="pk-change-arrow-head" d={paths.head} />
      </svg>
    </span>
  )
}

/**
 * Whether a replacement's new value starts on a line below its old one's first: its top past that line's middle. The old
 * value is everything before the new one, an element or text alike, read as a range.
 */
function underneath(replacement: HTMLElement): boolean {
  const now = replacement.querySelector(':scope > .pk-replacement-now')
  if (!now || now === replacement.firstChild) return false
  const range = replacement.ownerDocument.createRange()
  range.setStart(replacement, 0)
  range.setEndBefore(now)
  const first = [...range.getClientRects()].find(box => box.width > 0 || box.height > 0)
  if (!first) return false
  return now.getBoundingClientRect().top > first.top + first.height / 2
}

/**
 * Marks every replacement whose new value wraps under its old one, read with none marked: the mark only sets the new
 * value in and turns its arrow down (as wide either way), so it never moves the new value back beside the old one.
 */
const useReplacementLayout = layoutFit(replacements => {
  for (const replacement of replacements) replacement.removeAttribute(wrappedReplacementAttribute)
  const wrapped = replacements.filter(underneath)
  for (const replacement of wrapped) replacement.setAttribute(wrappedReplacementAttribute, '')
})

/** A value as a side of a replacement: an element as it is, bare text or anything else in a box of its own, read apart. */
function side(value: ReactNode): ReactNode {
  return isValidElement(value) ? value : <span className="pk-replacement-value">{value}</span>
}

/**
 * A replacement of one value by another, in a change's own marks (`ValueChange`'s pills or text marks, or a renderer's):
 * `was`, a `ChangeArrow`, then `now`, on one line where the two fit (`old → new`), else `now` on a line of its own under
 * `was`, after the arrow turned down (`↳`), its stem where `was`'s bottom edge turns straight
 * (`--pk-change-arrow-indent`: the pill's radius; none for text). Which, the kit measures on the page (`layoutFit`)
 * and marks (`wrappedReplacementAttribute`); a page drawn without layout shows the arrow across. `now` and its arrow
 * are held together, so the arrow never ends a line with nothing after it. The room after the arrowhead and above its
 * stem is the row's one gap (`space-1`), so the two read as one. Give the root's classes and data attributes (a
 * change's `data-projections-changed-value`) in `className` and `attributes`; `text` for values that are text, not
 * pills. Words for assistive technology are the values' own.
 */
export function Replacement({
  was,
  now,
  text = false,
  className,
  attributes,
}: {
  /** The old value, as the change draws it (a struck-through pill or mark). */
  was: ReactNode
  /** The new value, as the change draws it. */
  now: ReactNode
  /** The values are text (marks in a line), not pills: the arrow's stem stands at the old value's start. */
  text?: boolean
  className?: string | undefined
  /** Data attributes for the root, such as a change's `changedValue`. */
  attributes?: Record<`data-${string}`, string | undefined>
}) {
  const ref = useReplacementLayout(true)
  return (
    <span
      ref={ref}
      className={className ? `pk-replacement ${className}` : 'pk-replacement'}
      {...(text ? {'data-replacement': 'text'} : {})}
      {...attributes}
    >
      {side(was)}
      <span className="pk-replacement-now">
        <ChangeArrow />
        {side(now)}
      </span>
    </span>
  )
}
