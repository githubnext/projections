// What a Group puts under its header band, including any bare prose that needs a padded body.
import {Children, cloneElement, Fragment, isValidElement, type ReactElement, type ReactNode} from 'react'
import {DataTable} from './data-table.js'
import {Fold} from './fold.js'

const isFragment = (node: ReactNode): node is ReactElement<{children?: ReactNode}> => isValidElement(node) && node.type === Fragment

/** A fragment's children re-keyed under its own key, so keys from different fragments never collide once flattened. */
const underKey = (prefix: string, node: ReactNode) =>
  isValidElement(node) ? cloneElement(node, {key: `${prefix}/${String(node.key)}`}) : node

const flatChildren = (children: ReactNode): ReactNode[] =>
  Children.toArray(children).flatMap(child =>
    isFragment(child) ? flatChildren(child.props.children).map(node => underKey(String(child.key), node)) : [child],
  )

const isText = (node: ReactNode) => (typeof node === 'string' || typeof node === 'number') && String(node).trim() !== ''

const isEdgeBand = (node: ReactNode): node is ReactElement => isValidElement(node) && (node.type === DataTable || node.type === Fold)

/** The class a group whose body is the renderer's own rows, run edge to edge (`flush`), adds to its own. */
export const flushClass = (flush: boolean) => (flush ? 'pk-group-flush' : undefined)

/** Give bare prose a padded body without moving tables and folds away from the group's edges. */
export function GroupBody({padded, flush, children}: {padded: boolean; flush: boolean; children: ReactNode}) {
  if (padded) return <div className="pk-group-body">{children}</div>
  if (flush) return <>{children}</>
  const nodes = flatChildren(children)
  if (!nodes.some(isText)) return <>{children}</>
  if (!nodes.some(isEdgeBand)) return <div className="pk-group-body">{children}</div>

  // Each table or fold keeps its own key; a run of prose is keyed by the band it comes before, or as the tail.
  const parts: {key: string; nodes: ReactNode[]}[] = []
  let run: ReactNode[] = []
  for (const node of nodes) {
    if (isEdgeBand(node)) {
      const key = String(node.key)
      if (run.length) parts.push({key: `before:${key}`, nodes: run})
      parts.push({key, nodes: [node]})
      run = []
    } else {
      run.push(node)
    }
  }
  if (run.length) parts.push({key: 'tail', nodes: run})

  return (
    <>
      {parts.map(({key, nodes: part}) =>
        part.some(isText) ? (
          <div key={key} className="pk-group-body">
            {part}
          </div>
        ) : (
          <Fragment key={key}>{part}</Fragment>
        ),
      )}
    </>
  )
}
