// What a `Group` puts under its header band: its body as given, or wrapped in a padded body.
import type {ReactNode} from 'react'

/** Whether a body is words or a number alone, which no CSS can set in from the group's edge without a box of its own. */
const bareText = (children: ReactNode) => typeof children === 'string' || typeof children === 'number'

/** The class a group whose body is the renderer's own rows, run edge to edge (`flush`), adds to its own. */
export const flushClass = (flush: boolean) => (flush ? 'pk-group-flush' : undefined)

/**
 * A group's body: in a padded body (`pk-group-body`) when the group is `padded`, or when it holds words alone and
 * isn't `flush`; else as given, for the kit's styles to place each child (layout.css).
 */
export function GroupBody({padded, flush, children}: {padded: boolean; flush: boolean; children: ReactNode}) {
  if (padded || (!flush && bareText(children))) return <div className="pk-group-body">{children}</div>
  return <>{children}</>
}
