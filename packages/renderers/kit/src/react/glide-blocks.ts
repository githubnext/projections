// The blocks of a page a change of scope measures (`captureGlide`, `playGlide`): every element, or, on a page past
// `glideElementLimit`, each block that holds no item without what it holds, which moves with it.
import {ownViewChangeAttribute} from '@githubnext/projections-renderer-sdk/presentation'
import {glideElementLimit} from '../constants/glide-blocks.js'
import {glideGhostAttribute} from '../constants/glide-ghosts.js'

/** An element and the nearest of the page's blocks it sits in. */
export interface Block {
  element: Element
  parent: Element | undefined
}

/**
 * The page's blocks under `root`, in document order, each with the block it sits in: every element but what is inside
 * an SVG drawing, a subtree that moves itself (`ownViewChangeAttribute`) or a block `whole` takes as one, which moves
 * what it holds with it. Undefined past `glideElementLimit`.
 */
function blocks(root: Element, whole: (element: Element) => boolean = () => false): Block[] | undefined {
  const found: Block[] = []
  function visitChildren(element: Element, parent: Element | undefined): boolean {
    return [...element.children].every(child => visit(child, parent))
  }
  function visit(element: Element, parent: Element | undefined): boolean {
    if (found.length >= glideElementLimit) return false
    // What a glide draws leaving is no block of the page.
    if (element.hasAttribute(glideGhostAttribute)) return true
    found.push({element, parent})
    if (element instanceof SVGElement || element.hasAttribute(ownViewChangeAttribute) || whole(element)) return true
    return visitChildren(element, element)
  }
  return visitChildren(root, undefined) ? found : undefined
}

/**
 * The elements under `root` that are or hold an item (`data-entity-id`) or a fold that presents items
 * (`data-entity-aliases`): what a person follows across a view change.
 */
function itemHolders(root: Element): Set<Element> {
  const holders = new Set<Element>()
  for (const item of root.querySelectorAll('[data-entity-id], [data-entity-aliases]')) {
    for (let element: Element | null = item; element && element !== root && !holders.has(element); element = element.parentElement) {
      holders.add(element)
    }
  }
  return holders
}

/** The page's blocks a glide measures (`pageBlocks`), and the blocks it measured without what they hold. */
export interface PageBlocks {
  found: Block[]
  whole: ReadonlySet<Element>
}

/**
 * The page's blocks under `root` that a glide measures, with the blocks `held` whole (those the old view's measure
 * took whole): every block, or, on a page past `glideElementLimit`, each block that holds no item without what it holds
 * (a card's fields, a label's runs), which moves with it, so a large page still glides every item. Undefined when that
 * is still past the limit.
 */
export function pageBlocks(root: Element, held: ReadonlySet<Element> = new Set()): PageBlocks | undefined {
  const every = blocks(root, element => held.has(element))
  if (every) return {found: every, whole: held}
  const holders = itemHolders(root)
  const whole = new Set<Element>()
  const found = blocks(root, element => {
    if (!held.has(element) && holders.has(element)) return false
    whole.add(element)
    return true
  })
  return found && {found, whole}
}

/**
 * The blocks each capture measured without what they hold (`pageBlocks`): the glide to the next view doesn't measure
 * what they hold either, which has no box in the old view to move from.
 */
export const heldWhole = new WeakMap<object, ReadonlySet<Element>>()
