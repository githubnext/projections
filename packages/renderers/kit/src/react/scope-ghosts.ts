// What a change of scope takes off the page, drawn leaving: the browser has already removed it when the glide plays, so
// each block the new view drops is drawn again as a ghost, where the old view had it, fading out (`departureFrames`).
// A ghost is the block's own elements, copied, under copies of what it sat in as the old view drew it (`display:
// contents`, so the page's styles still reach it), among hidden stand-ins for its old siblings, clipped as it was, and
// each of its own blocks placed where the old view had it, so it looks as it did.
import {departureFrames, type GlideBox} from '../scope-glide.js'
import {glideGhostLimit} from '../constants/glide-ghosts.js'

/** What a ghost needs of the old view (`GlideCapture`). */
export interface GhostCapture {
  boxes: ReadonlyMap<Element, GlideBox>
  parents: ReadonlyMap<Element, Element>
  children: ReadonlyMap<Element, readonly Element[]>
  attributes: ReadonlyMap<Element, readonly (readonly [name: string, value: string])[]>
  clips: ReadonlySet<Element>
  opacities: ReadonlyMap<Element, number>
}

/** A ghost drawn, and its frames over the change: as `departureFrames`, `x` and `y` from where it was, on screen. */
export interface Ghost {
  element: Element
  frames: {offset: number; x: number; y: number; opacity: number}[]
}

/** Attributes a ghost doesn't copy: an element's `id` is its own, and a copy isn't focused, announced or selected. */
const uncopied = new Set(['id', 'tabindex', 'role', 'aria-label', 'aria-labelledby', 'aria-describedby', 'data-entity-aliases'])

/** The nearest block `element` sat in that draws a box: through any between that draws none (`display: contents`). */
function boxedHolder(captured: GhostCapture, element: Element): Element | undefined {
  let holder = captured.parents.get(element)
  while (holder && !captured.boxes.has(holder) && captured.parents.has(holder)) holder = captured.parents.get(holder)
  return holder
}

/**
 * The blocks the old view drew that the new one doesn't (`captured`): each removed from the page while the nearest
 * block it sat in that draws a box stays, outermost first, up to `glideGhostLimit`. One whose holder left too is drawn
 * with it.
 */
export function departedBlocks(captured: GhostCapture): Element[] {
  const departed: Element[] = []
  for (const element of captured.boxes.keys()) {
    if (departed.length >= glideGhostLimit) break
    if (!element.isConnected && boxedHolder(captured, element)?.isConnected) departed.push(element)
  }
  return departed
}

/** A shallow copy of `element` as the old view drew it (`captured`), with `style` after its own. */
function copyOf(element: Element, captured: GhostCapture, style: string): Element {
  const copy = element.ownerDocument.createElementNS(element.namespaceURI, element.localName)
  const attributes = captured.attributes.get(element) ?? [...element.attributes].map(({name, value}) => [name, value] as const)
  for (const [name, value] of attributes) if (!uncopied.has(name)) copy.setAttribute(name, value)
  copy.setAttribute('style', `${copy.getAttribute('style') ?? ''};${style}`)
  return copy
}

/**
 * Copies of what ghosts sit in, as the old view drew it: each block's copy draws no box (`display: contents`), so the
 * page's styles reach what it holds, and holds hidden stand-ins for each of its old blocks, with their attributes, in
 * their order, so styles that read a ghost's place among its siblings (`:nth-child(even of .row)`) read it as they did.
 * A ghost, or a copy of a block it sits in, takes its stand-in's place. Built once for all the ghosts of a change.
 */
class GhostFrames {
  private readonly captured: GhostCapture
  private readonly copies = new Map<Element, Element>()
  private readonly standIns = new Map<Element, Element>()

  constructor(captured: GhostCapture, root: Element, layer: Element) {
    this.captured = captured
    this.copies.set(root, layer)
    this.fill(layer, root)
  }

  /** The copy `element`'s ghost goes in: the copy of the block it sat in, made with those it sat in, if not made yet. */
  holder(element: Element): Element | undefined {
    const parent = this.captured.parents.get(element)
    return parent && this.copy(parent)
  }

  /** Puts `copy` where `original` sat in `holder`: in its stand-in's place. */
  seat(holder: Element, original: Element, copy: Element): void {
    const standIn = this.standIns.get(original)
    if (standIn) standIn.replaceWith(copy)
    else holder.appendChild(copy)
  }

  private copy(element: Element): Element | undefined {
    const made = this.copies.get(element)
    if (made) return made
    const holder = this.holder(element)
    if (!holder) return undefined
    const copy = copyOf(element, this.captured, 'display:contents')
    this.seat(holder, element, copy)
    this.copies.set(element, copy)
    this.fill(copy, element)
    return copy
  }

  private fill(copy: Element, element: Element): void {
    for (const child of this.captured.children.get(element) ?? []) {
      const standIn = copyOf(child, this.captured, 'display:none')
      copy.appendChild(standIn)
      this.standIns.set(child, standIn)
    }
  }
}

/**
 * Where what `element` sat in clipped it (`captured.clips`), on screen: their old boxes, met, or none. Its ghost sits
 * in copies that draw no box, so it is clipped to this instead.
 */
function clipOf(element: Element, captured: GhostCapture): GlideBox | undefined {
  let clip: GlideBox | undefined
  for (let each = captured.parents.get(element); each; each = captured.parents.get(each)) {
    const box = captured.clips.has(each) ? captured.boxes.get(each) : undefined
    if (!box) continue
    const [x, y] = [Math.max(box.x, clip?.x ?? box.x), Math.max(box.y, clip?.y ?? box.y)]
    const right = Math.min(box.x + box.width, clip ? clip.x + clip.width : Infinity)
    const bottom = Math.min(box.y + box.height, clip ? clip.y + clip.height : Infinity)
    clip = {x, y, width: Math.max(0, right - x), height: Math.max(0, bottom - y)}
  }
  return clip
}

/** Clips `ghost`, drawn at `was`, to `clip`, on screen, in its own units (`scale`). */
function clipTo(ghost: HTMLElement | SVGElement, was: GlideBox, clip: GlideBox, scale: {x: number; y: number}): void {
  const top = Math.max(0, clip.y - was.y) / scale.y
  const right = Math.max(0, was.x + was.width - (clip.x + clip.width)) / scale.x
  const bottom = Math.max(0, was.y + was.height - (clip.y + clip.height)) / scale.y
  const left = Math.max(0, clip.x - was.x) / scale.x
  ghost.style.clipPath = `inset(${top}px ${right}px ${bottom}px ${left}px)`
}

/** Every element under `element`, it included, without what is not its own (`id`) or makes it focusable. */
function strip(element: Element): void {
  for (const each of [element, ...element.querySelectorAll('*')]) for (const name of uncopied) each.removeAttribute(name)
}

/** Where a ghost is drawn from: its layer's top left on screen, and how much larger than its layout the layer is drawn. */
interface Ground {
  origin: {x: number; y: number}
  scale: {x: number; y: number}
}

/** Places `element` at `box`, on screen, as drawn in a layer at `ground`. */
function place(element: HTMLElement | SVGElement, box: GlideBox, {origin, scale}: Ground): void {
  Object.assign(element.style, {
    position: 'absolute',
    left: `${(box.x - origin.x) / scale.x}px`,
    top: `${(box.y - origin.y) / scale.y}px`,
    width: `${box.width / scale.x}px`,
    height: `${box.height / scale.y}px`,
    margin: '0',
    boxSizing: 'border-box',
  })
}

/**
 * Draws each copy placed (`placed`) that its own transform draws at another size than its box at that box: its box
 * was measured with the transform, which the copy keeps. Resized, then moved, all copies at once each time.
 */
function untransform(placed: readonly (readonly [HTMLElement | SVGElement, GlideBox])[], {scale}: Ground): void {
  const skewed = placed.filter(([element]) => getComputedStyle(element).transform !== 'none')
  const drawn = skewed.map(([element]) => element.getBoundingClientRect())
  skewed.forEach(([element, box], index) => {
    const {width, height} = drawn[index] ?? box
    if (width > 0) element.style.width = `${(box.width / scale.x) * (box.width / width)}px`
    if (height > 0) element.style.height = `${(box.height / scale.y) * (box.height / height)}px`
  })
  const resized = skewed.map(([element]) => element.getBoundingClientRect())
  skewed.forEach(([element, box], index) => {
    const at = resized[index]
    if (!at) return
    element.style.left = `${Number.parseFloat(element.style.left) + (box.x - at.x) / scale.x}px`
    element.style.top = `${Number.parseFloat(element.style.top) + (box.y - at.y) / scale.y}px`
  })
}

/** Whether `element` holds text of its own, beside its child elements: then they flow with it, as they did. */
const holdsText = (element: Element) =>
  [...element.childNodes].some(node => node.nodeType === Node.TEXT_NODE && (node.textContent?.trim() ?? '') !== '')

const placeable = (element: Node | undefined): element is HTMLElement | SVGElement =>
  element instanceof HTMLElement || element instanceof SVGElement

/**
 * Copies `element` into the copy of what it sat in (`frames`), in its place among its siblings, clipped as it was, and
 * places it, and its own blocks, where the old view had them. Returns what it placed, each with its box.
 */
function copyBlock(
  element: Element,
  was: GlideBox,
  frames: GhostFrames,
  captured: GhostCapture,
  ground: Ground,
): [HTMLElement | SVGElement, GlideBox][] {
  const holder = frames.holder(element)
  if (!holder) return []
  const ghost = element.cloneNode(true)
  if (!placeable(ghost)) return []
  strip(ghost)
  ghost.setAttribute('aria-hidden', 'true')
  ghost.setAttribute('inert', '')
  frames.seat(holder, element, ghost)
  place(ghost, was, ground)
  const clip = clipOf(element, captured)
  if (clip) clipTo(ghost, was, clip, ground.scale)
  const placed: [HTMLElement | SVGElement, GlideBox][] = [[ghost, was]]
  if (holdsText(element)) return placed
  // Its own blocks where they were, inside its border, so a row of a grid or a table keeps its cells' places.
  const style = getComputedStyle(ghost)
  const inside = {
    origin: {
      x: was.x + Number.parseFloat(style.borderLeftWidth || '0') * ground.scale.x,
      y: was.y + Number.parseFloat(style.borderTopWidth || '0') * ground.scale.y,
    },
    scale: ground.scale,
  }
  const copies = [...ghost.children]
  for (const [index, original] of [...element.children].entries()) {
    const box = captured.boxes.get(original)
    const child = copies[index]
    if (!box || !placeable(child)) continue
    place(child, box, inside)
    placed.push([child, box])
  }
  return placed
}

/**
 * Draws each block `captured` had that the new view drops (`departedBlocks`) as a ghost in `layer`: where the old view
 * had it, as present as it was drawn, under copies of what it sat in up to `root`, its own blocks where they were. Each
 * leaves for the fold that now presents it (`folds`, by its `data-entity-id`), where there is one. Returns the ghosts
 * with their frames over `duration`.
 */
export function drawGhosts(
  root: Element,
  layer: HTMLElement,
  captured: GhostCapture,
  folds: ReadonlyMap<string, GlideBox>,
  duration: number,
  scale: {x: number; y: number},
): Ghost[] {
  const departed = departedBlocks(captured)
  if (!departed.length) return []
  const {x, y} = layer.getBoundingClientRect()
  const ground = {origin: {x, y}, scale}
  const placed: [HTMLElement | SVGElement, GlideBox][] = []
  const holders = new GhostFrames(captured, root, layer)
  const ghosts = departed.flatMap(element => {
    const was = captured.boxes.get(element)
    if (!was) return []
    const drawn = copyBlock(element, was, holders, captured, ground)
    const ghost = drawn[0]?.[0]
    if (!ghost) return []
    placed.push(...drawn)
    const id = element.getAttribute('data-entity-id')
    const presence = captured.opacities.get(element) ?? 1
    const frames = departureFrames(was, id === null ? undefined : folds.get(id), duration)
    return [{element: ghost, frames: frames.map(each => ({...each, opacity: each.opacity * presence}))}]
  })
  untransform(placed, ground)
  return ghosts
}
