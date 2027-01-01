// A change's sign before what it marks (a value, a list member, a chip): the change's icon, never a text glyph.
import type {IconName} from '@githubnext/projections-renderer-sdk/protocol'
import {statusIcons, type ChangeClassification} from '../emphasis.js'

/** No break between a sign and what follows it (U+2060 WORD JOINER). */
const wordJoiner = '\u2060'

/** The icon each change's sign draws: its status icon (`statusIcons`), in its bare variant, not encircled. */
export const signIcons: Partial<Record<ChangeClassification, IconName>> = {
  added: statusIcons.added,
  removed: statusIcons.removed,
  modified: statusIcons.modified,
  renamed: statusIcons.renamed,
}

/**
 * A change's sign: its icon (`signIcons`), bare, not encircled (the filled badge is for status beside its word), in a box of its own, hidden from assistive technology (the change is said in
 * words beside it). Never a text `+`, `−` or `~` (packages/renderers/README.md#change-marks, the `status-glyphs`
 * check). `attributes` mark how it is painted (`data-change-hue`, `data-paint`). In running text it is joined to what
 * follows it (`joined`, the default): an icon is a box a line may break after, and a sign never ends a line apart from
 * what it marks. A chip's sign, an item of its flex row, is not (`joined={false}`): text there would be an item of its
 * own.
 */
export function ChangeSign({
  change,
  className,
  attributes,
  joined = true,
}: {
  change: ChangeClassification
  className: string
  attributes?: Record<string, string>
  joined?: boolean
}) {
  const name = signIcons[change]
  if (!name) return null
  const sign = <span className={`pk-icon ${className}`} data-icon={name} data-icon-variant="bare" aria-hidden="true" {...attributes} />
  if (!joined) return sign
  return (
    <>
      {sign}
      {wordJoiner}
    </>
  )
}
