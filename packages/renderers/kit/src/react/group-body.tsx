// What a Group puts under its header band, including any bare prose that needs a padded body.
import {Children, Fragment, isValidElement, type ReactElement, type ReactNode} from 'react'
import {DataTable} from './data-table.js'
import {Fold} from './fold.js'

const isFragment = (node: ReactNode): node is ReactElement<{children?: ReactNode}> => isValidElement(node) && node.type === Fragment

const flatChildren = (children: ReactNode): ReactNode[] =>
  Children.toArray(children).flatMap(child => (isFragment(child) ? flatChildren(child.props.children) : [child]))

const isText = (node: ReactNode) => (typeof node === 'string' || typeof node === 'number') && String(node).trim() !== ''

const isEdgeBand = (node: ReactNode) => isValidElement(node) && (node.type === DataTable || node.type === Fold)

/** The class a group whose body is the renderer's own rows, run edge to edge (`flush`), adds to its own. */
export const flushClass = (flush: boolean) => (flush ? 'pk-group-flush' : undefined)

/** Give bare prose a padded body without moving tables and folds away from the group's edges. */
export function GroupBody({padded, flush, children}: {padded: boolean; flush: boolean; children: ReactNode}) {
  if (padded) return <div className="pk-group-body">{children}</div>
  if (flush) return <>{children}</>
  const nodes = flatChildren(children)
  if (!nodes.some(isText)) return <>{children}</>
  if (!nodes.some(isEdgeBand)) return <div className="pk-group-body">{children}</div>

  const parts: ReactNode[][] = []
  let run: ReactNode[] = []
  for (const node of nodes) {
    if (isEdgeBand(node)) {
      if (run.length) parts.push(run)
      parts.push([node])
      run = []
    } else {
      run.push(node)
    }
  }
  if (run.length) parts.push(run)

  return (
    <>
      {parts.map((part, index) =>
        part.some(isText) ? (
          <div key={index} className="pk-group-body">
            {part}
          </div>
        ) : (
          <Fragment key={index}>{part}</Fragment>
        ),
      )}
    </>
  )
}
