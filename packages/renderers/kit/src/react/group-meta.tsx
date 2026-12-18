// A group header's meta (`Group`'s `meta`): muted text that describes the group, on a line of the band's own under its
// title (layout.css), outside the heading that names it.
import type {ReactNode} from 'react'
import {breakable} from './breakable.js'

/** The section's description: the meta line's ID, where the group has meta. */
export function metaDescription(meta: ReactNode, id: string): string | undefined {
  return meta === undefined ? undefined : id
}

/** The meta line, or nothing for a group without meta. Text wraps between its words (`BreakableText`). */
export function GroupMeta({meta, id}: {meta: ReactNode; id: string}) {
  if (meta === undefined) return null
  return (
    <span className="pk-group-meta pk-group-aside pk-label" id={id}>
      {breakable(meta)}
    </span>
  )
}
