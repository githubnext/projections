// What a `Group` puts under its header band: its body as given, or wrapped in a padded body.
import {Children, Fragment, isValidElement, type ReactElement, type ReactNode} from 'react'

/** A fragment, whose children are its parent's as far as layout goes. */
const isFragment = (node: ReactNode): node is ReactElement<{children?: ReactNode}> => isValidElement(node) && node.type === Fragment

/**
 * Whether a body holds text of its own, through arrays and fragments (`Count: {count}`, `<>words</>`): text nodes no CSS
 * can set in from the group's edge without a box around them.
 */
function holdsText(children: ReactNode): boolean {
  return Children.toArray(children).some(child => {
    if (typeof child === 'string' || typeof child === 'number') return String(child).trim() !== ''
    return isFragment(child) && holdsText(child.props.children)
  })
}

/** The class a group whose body is the renderer's own rows, run edge to edge (`flush`), adds to its own. */
export const flushClass = (flush: boolean) => (flush ? 'pk-group-flush' : undefined)

/**
 * A group's body: in a padded body (`pk-group-body`) when the group is `padded`, or when it holds text of its own and
 * isn't `flush`; else as given, for the kit's styles to place each child (layout.css).
 */
export function GroupBody({padded, flush, children}: {padded: boolean; flush: boolean; children: ReactNode}) {
  if (padded || (!flush && holdsText(children))) return <div className="pk-group-body">{children}</div>
  return <>{children}</>
}
