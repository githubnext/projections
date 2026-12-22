// Subtrees marked off the design system (`data-projections-off-system="<reason>"`): every measurement of a look check
// (`lookChecks`) passes them by through `offSystem`, and the runner lists them with their reasons (probe call
// `offSystem`), so a review sees what was left out.
import type {OffSystemSubtree} from '../types.js'
import {describe, visible} from './paint.js'

/** The attribute that marks a subtree as styled off the design system, with the reason as its value. */
export const offSystemAttribute = 'data-projections-off-system'

const marked = `[${offSystemAttribute}]`

/**
 * Whether a node lies in a subtree marked off the design system, for a look measurement to pass it by. Made once per
 * measurement for the document it reads, it answers `false` at once when nothing there is marked.
 */
export function offSystem(root: ParentNode = document): (node: Node) => boolean {
  // A document's search covers its root element; an element's covers only what it holds, so it may itself be marked.
  const markedRoot = root instanceof Element && root.closest(marked) !== null
  if (!markedRoot && !root.querySelector(marked)) return () => false
  return node => {
    const element = node instanceof Element ? node : node.parentElement
    return element ? element.closest(marked) !== null : false
  }
}

/** The outermost marked subtrees in `root`: those no other marked subtree holds. */
export function offSystemRoots(root: ParentNode = document): Element[] {
  return [...root.querySelectorAll(marked)].filter(element => !element.parentElement?.closest(marked))
}

/** Whether a subtree draws anything: its root, or what it holds (a `display: contents` root has no box of its own). */
const drawsAnything = (element: Element) => visible(element) || [...element.querySelectorAll('*')].some(part => visible(part))

/**
 * The outermost marked subtrees the document draws (outside host chrome), each with the reason it gives, as the runner
 * lists them for a look check.
 */
export function offSystemSubtrees(root: ParentNode = document): OffSystemSubtree[] {
  return offSystemRoots(root)
    .filter(element => !element.closest('[data-projections-host-overlay]') && drawsAnything(element))
    .map(element => ({element: describe(element), reason: element.getAttribute(offSystemAttribute)?.trim() ?? ''}))
}
