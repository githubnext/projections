// A group header's meta (`Group`'s `meta`): muted text that describes the group, on a line of the band's own under its
// title (layout.css), outside the heading that names it.
import type {ReactNode} from 'react'
import {breakable} from './breakable.js'

/** Whether there is meta to draw: an empty React value (`undefined`, `null`, `false` or `''`, as `cond && text` gives) is none. */
const drawn = (meta: ReactNode) => meta !== undefined && meta !== null && meta !== false && meta !== ''

/** The section's description: the meta line's ID, where the group has meta to draw. */
export function metaDescription(meta: ReactNode, id: string): string | undefined {
  return drawn(meta) ? id : undefined
}

/** The meta line, or nothing (no line, no blank row) for a group without meta or with an empty value. Text wraps between its words (`BreakableText`). */
export function GroupMeta({meta, id}: {meta: ReactNode; id: string}) {
  if (!drawn(meta)) return null
  return (
    <span className="pk-group-meta pk-group-aside pk-label" id={id}>
      {breakable(meta)}
    </span>
  )
}
