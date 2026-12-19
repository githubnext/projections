// The page's glide across a change of scope: the shell measures every block of the page as the host's new scope
// arrives (`captureGlide`), then, once the new scope is drawn, plays each block from where it was to where it is
// (`playGlide`), so a renderer whose lists fold with the kit gets it without code of its own.
import {ownViewChangeAttribute, viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import {glideFrames, planGlide, type GlideBox, type GlideItem} from '../scope-glide.js'
import {glideElementLimit} from '../constants.js'

/** The page's blocks as the old view drew them: each element's box, its item, and what each closed fold presented. */
export interface GlideCapture {
  /** Each element's box. */
  boxes: ReadonlyMap<Element, GlideBox>
  /** Each element's `data-entity-id`: an element drawn for another item since is another block. */
  ids: ReadonlyMap<Element, string | null>
  /** The box of the closed fold that presented each item (`data-entity-aliases`), which the item opens out of. */
  folds: ReadonlyMap<string, GlideBox>
}

/** An element and the nearest of the page's blocks it sits in. */
interface Block {
  element: Element
  parent: Element | undefined
}

/**
 * The page's blocks under `root`, in document order, each with the block it sits in: every element but what is inside
 * an SVG drawing or a subtree that moves itself (`ownViewChangeAttribute`). Undefined past `glideElementLimit`.
 */
function blocks(root: Element): Block[] | undefined {
  const found: Block[] = []
  const visit = (element: Element, parent: Element | undefined): boolean => {
    if (found.length >= glideElementLimit) return false
    found.push({element, parent})
    if (element instanceof SVGElement || element.hasAttribute(ownViewChangeAttribute)) return true
    for (const child of element.children) if (!visit(child, element)) return false
    return true
  }
  for (const child of root.children) if (!visit(child, undefined)) return undefined
  return found
}

const box = (element: Element): GlideBox | undefined => {
  const {x, y, width, height} = element.getBoundingClientRect()
  return width || height ? {x, y, width, height} : undefined
}

const presents = (element: Element): readonly string[] => {
  const aliases = element.getAttribute(entityAliasesAttribute)
  if (!aliases) return []
  try {
    const parsed: unknown = JSON.parse(aliases)
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : []
  } catch {
    return []
  }
}

/** How much larger than its layout an element is drawn, across and down: 1 unless it or what it sits in is scaled. */
function drawnScale(element: Element | null): {x: number; y: number} {
  if (!(element instanceof HTMLElement) || !element.offsetWidth || !element.offsetHeight) return {x: 1, y: 1}
  const {width, height} = element.getBoundingClientRect()
  return {x: width / element.offsetWidth || 1, y: height / element.offsetHeight || 1}
}

/** Measures the page under `root` as drawn now, mid-glide included, for the glide to the next view (`playGlide`). */
export function captureGlide(root: Element): GlideCapture | undefined {
  const found = blocks(root)
  if (!found) return undefined
  const boxes = new Map<Element, GlideBox>()
  const ids = new Map<Element, string | null>()
  const folds = new Map<string, GlideBox>()
  for (const {element} of found) {
    const drawn = box(element)
    if (!drawn) continue
    boxes.set(element, drawn)
    ids.set(element, element.getAttribute('data-entity-id'))
    for (const id of presents(element)) folds.set(id, drawn)
  }
  return {boxes, ids, folds}
}

/**
 * The animations the page's glide started: a renderer's own view change carries `viewChangeAnimationId` too, so a check
 * waits for it, and the glide stops only its own.
 */
const glides = new WeakSet<Animation>()

/** Cancels the glide under `root`, if one plays: its blocks drawn where the view puts them. A renderer's own moves play on. */
export function stopGlide(root: Element): void {
  for (const animation of root.getAnimations({subtree: true})) if (glides.has(animation)) animation.cancel()
}

/**
 * Moves the page under `root` from the view `captured` measured to the one drawn now: each block both draw from its old
 * box to its new one, and each block only the new view draws fading in where it goes, or out of the fold that presented
 * it (`planGlide`), all on the view change clock. A block keeps its own translate, transform and opacity: the glide adds
 * its offset to its translate (before its transform, so the block's own scale doesn't scale it) and ends on its opacity. The animations carry `viewChangeAnimationId`, so a check can wait for them.
 */
export function playGlide(root: Element, captured: GlideCapture): void {
  stopGlide(root)
  const found = blocks(root)
  if (!found) return
  const items: GlideItem<Element>[] = []
  const drawn = new Set<Element>()
  // A block without a box (`display: contents`, an empty element) passes its parent on to what it holds.
  const parents = new Map<Element, Element | undefined>()
  for (const {element, parent} of found) {
    const carrier = parent === undefined || drawn.has(parent) ? parent : parents.get(parent)
    parents.set(element, carrier)
    const now = box(element)
    if (!now) continue
    drawn.add(element)
    const id = element.getAttribute('data-entity-id')
    const same = captured.ids.has(element) && captured.ids.get(element) === id
    const was = same ? captured.boxes.get(element) : undefined
    items.push({
      key: element,
      parent: carrier,
      was,
      now,
      from: was || id === null ? undefined : captured.folds.get(id),
      own: element.hasAttribute(ownViewChangeAttribute),
    })
  }
  const {steps, duration} = planGlide(items)
  if (!steps.length) return
  for (const step of steps) {
    const frames = glideFrames(step, duration, step.arrives ? Number(getComputedStyle(step.key).opacity) : 1)
    const timing = {duration, id: viewChangeAnimationId}
    if (step.offset.x || step.offset.y) {
      // The offset is on screen; a translate is drawn at the scale of what the block sits in (a zoomed stage, say), and,
      // as the `translate` property, before the block's own transform, so its own scale or rotation leaves it whole.
      const {x: sx, y: sy} = drawnScale(step.key.parentElement)
      started(
        step.key.animate(
          frames.map(({offset, x, y}) => ({offset, translate: `${x / sx}px ${y / sy}px`})),
          {...timing, composite: 'add'},
        ),
      )
    }
    if (step.arrives) {
      started(
        step.key.animate(
          frames.map(({offset, opacity}) => ({offset, opacity})),
          timing,
        ),
      )
    }
  }
}

/**
 * Draws a just-made animation at its start in this frame: an engine may otherwise wait for its next rendering update to
 * resolve its time, and paint the page at rest, where the glide is going, for a frame before drawing it back where it was.
 */
export function startNow(animation: Animation): Animation {
  animation.currentTime = 0
  return animation
}

/** A glide's animation, started now (`startNow`) and noted as the glide's own (`stopGlide`). */
function started(animation: Animation): void {
  glides.add(startNow(animation))
}
