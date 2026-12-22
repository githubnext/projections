// What a change of scope takes off the page, drawn leaving: the browser has already removed it when the glide plays, so
// each block the new view drops is drawn again as a ghost, where the old view had it, fading out (`departureFrames`).
// A ghost is the block's own elements, copied, under copies of what it sat in as the old view drew it (`display:
// contents`, so the page's styles still reach it), among hidden stand-ins for its old siblings, clipped as it was, and
// each of its own blocks placed where the old view had it, so it looks as it did.
import {departureFrames, type GlideBox} from '../scope-glide.js'
import {ghostLayerStyle, glideGhostIdPrefix, glideGhostLimit} from '../constants/glide-ghosts.js'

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
/** What a ghost layer doesn't take of the root it stands in for: what names it as an item, and its own style. */
const unlayered = new Set(['data-entity-id', 'style'])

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

/**
 * A layer to draw ghosts in under `root`, standing in for it: a shallow copy of it (its tag and attributes, so styles
 * that read the root, `.page > .row`, still reach a ghost row in it), drawing nothing itself, taking no room or pointer,
 * hidden from assistive technology.
 */
export function layerOf(root: Element): HTMLElement | SVGElement {
  const layer = root.ownerDocument.createElementNS(root.namespaceURI, root.localName)
  for (const {name, value} of root.attributes) if (!uncopied.has(name) && !unlayered.has(name)) layer.setAttribute(name, value)
  layer.setAttribute('aria-hidden', 'true')
  if (!(layer instanceof HTMLElement || layer instanceof SVGElement)) {
    throw new TypeError(`A ${root.localName} can't hold a scope switch's ghosts`)
  }
  layer.setAttribute('style', ghostLayerStyle)
  return layer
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
  const own = getComputedStyle(ghost)
  if (own.clipPath === 'none') {
    ghost.style.clipPath = `inset(${top}px ${right}px ${bottom}px ${left}px)`
    return
  }
  // Clipped already (its own clip, mask or shape): clipped to what held it by a mask instead, so both apply.
  if (own.maskImage !== 'none') return
  const [width, height] = [was.width / scale.x - left - right, was.height / scale.y - top - bottom]
  Object.assign(ghost.style, {
    maskImage: 'linear-gradient(#000, #000)',
    maskRepeat: 'no-repeat',
    maskPosition: `${left}px ${top}px`,
    maskSize: `${Math.max(0, width)}px ${Math.max(0, height)}px`,
    maskOrigin: 'border-box',
  })
}

let ghostIds = 0

/** `value` with each reference to an ID `fresh` renames (`#id`, `url(#id)`) pointed at the new ID. */
function renamed(value: string, fresh: ReadonlyMap<string, string>): string {
  return value.replaceAll(/#([^\s"')]+)/gu, (whole, id: string) => {
    const name = fresh.get(id)
    return name === undefined ? whole : `#${name}`
  })
}

/**
 * Every element under `element`, it included, without what is not its own or makes it focusable. An ID that something
 * in the copy refers to (an SVG `textPath`'s arc, a mask, a clip) is renamed, fresh, with each reference to it, so the
 * copy draws as the block did; every other ID goes.
 */
function strip(element: Element): void {
  const all = [element, ...element.querySelectorAll('*')]
  const ids = new Set(all.flatMap(each => each.getAttribute('id') ?? []))
  const fresh = new Map<string, string>()
  for (const each of all) {
    for (const {value} of each.attributes) {
      for (const [, id] of value.matchAll(/#([^\s"')]+)/gu)) {
        if (id && ids.has(id) && !fresh.has(id)) fresh.set(id, `${glideGhostIdPrefix}${(ghostIds += 1)}`)
      }
    }
  }
  for (const each of all) {
    const id = each.getAttribute('id')
    for (const name of uncopied) each.removeAttribute(name)
    const name = id === null ? undefined : fresh.get(id)
    if (name !== undefined) each.setAttribute('id', name)
    if (!fresh.size) continue
    for (const {name: attribute, value} of each.attributes) {
      if (attribute !== 'id' && value.includes('#')) each.setAttribute(attribute, renamed(value, fresh))
    }
  }
}

/** A copy placed, the box it is drawn at on screen, and how much larger than its own px what it sits in is drawn. */
type Placed = readonly [element: HTMLElement | SVGElement, box: GlideBox, unit: {x: number; y: number}]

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
 * was measured with the transform, which the copy keeps. Resized, then moved by its offset on screen in the px of what
 * it sits in (`unit`, how much larger than them it is drawn), all copies at once each time.
 */
function untransform(placed: readonly Placed[]): void {
  const skewed = placed.filter(([element]) => getComputedStyle(element).transform !== 'none')
  const drawn = skewed.map(([element]) => element.getBoundingClientRect())
  skewed.forEach(([element, box], index) => {
    const {width, height} = drawn[index] ?? box
    if (width > 0) element.style.width = `${Number.parseFloat(element.style.width) * (box.width / width)}px`
    if (height > 0) element.style.height = `${Number.parseFloat(element.style.height) * (box.height / height)}px`
  })
  const resized = skewed.map(([element]) => element.getBoundingClientRect())
  skewed.forEach(([element, box, unit], index) => {
    const at = resized[index]
    if (!at) return
    element.style.left = `${Number.parseFloat(element.style.left) + (box.x - at.x) / unit.x}px`
    element.style.top = `${Number.parseFloat(element.style.top) + (box.y - at.y) / unit.y}px`
  })
}

/** Whether `element` holds text of its own, beside its child elements: then they flow with it, as they did. */
const holdsText = (element: Element) =>
  [...element.childNodes].some(node => node.nodeType === Node.TEXT_NODE && (node.textContent?.trim() ?? '') !== '')

const placeable = (element: Node | undefined): element is HTMLElement | SVGElement =>
  element instanceof HTMLElement || element instanceof SVGElement

/**
 * Copies `element` into the copy of what it sat in (`frames`), in its place among its siblings, clipped as it was, and
 * places it where the old view had it. Returns the copy and its box.
 */
function copyBlock(
  element: Element,
  was: GlideBox,
  frames: GhostFrames,
  captured: GhostCapture,
  ground: Ground,
): [HTMLElement | SVGElement, GlideBox] | undefined {
  const holder = frames.holder(element)
  if (!holder) return undefined
  const ghost = element.cloneNode(true)
  if (!placeable(ghost)) return undefined
  strip(ghost)
  ghost.setAttribute('aria-hidden', 'true')
  ghost.setAttribute('inert', '')
  frames.seat(holder, element, ghost)
  place(ghost, was, ground)
  const clip = clipOf(element, captured)
  if (clip) clipTo(ghost, was, clip, ground.scale)
  return [ghost, was]
}

/** `element`'s own transform, about its origin, in its own px: identity when it has none. */
function ownTransform(element: Element): DOMMatrix {
  const style = getComputedStyle(element)
  if (style.transform === 'none' || style.transform === '') return new DOMMatrix()
  const [x = 0, y = 0] = style.transformOrigin.split(' ').map(Number.parseFloat)
  return new DOMMatrix().translate(x, y).multiply(new DOMMatrix(style.transform)).translate(-x, -y)
}

/**
 * Places the copies of `element`'s own blocks in its ghost (`ghost`, already drawn where it was) where the old view had
 * them, so a row of a grid or a table keeps its cells' places: each box, measured on screen through the ghost's own
 * transform, read back into the ghost's own px inside its border. Returns them, each with its box and how much larger
 * than their own px they are drawn.
 */
function placeChildren(ghost: HTMLElement | SVGElement, element: Element, captured: GhostCapture, ground: Ground): Placed[] {
  const style = getComputedStyle(ghost)
  const inverse = ownTransform(ghost).inverse()
  const [left, top] = [Number.parseFloat(ghost.style.left), Number.parseFloat(ghost.style.top)]
  const [borderLeft, borderTop] = [Number.parseFloat(style.borderLeftWidth || '0'), Number.parseFloat(style.borderTopWidth || '0')]
  const local = (x: number, y: number) =>
    inverse.transformPoint(new DOMPoint((x - ground.origin.x) / ground.scale.x - left, (y - ground.origin.y) / ground.scale.y - top))
  const drawn = ownTransform(ghost)
  const unit = {x: ground.scale.x * Math.hypot(drawn.a, drawn.b), y: ground.scale.y * Math.hypot(drawn.c, drawn.d)}
  const copies = [...ghost.children]
  return [...element.children].flatMap((original, index): Placed[] => {
    const box = captured.boxes.get(original)
    const child = copies[index]
    if (!box || !placeable(child)) return []
    const [start, end] = [local(box.x, box.y), local(box.x + box.width, box.y + box.height)]
    Object.assign(child.style, {
      position: 'absolute',
      left: `${Math.min(start.x, end.x) - borderLeft}px`,
      top: `${Math.min(start.y, end.y) - borderTop}px`,
      width: `${Math.abs(end.x - start.x)}px`,
      height: `${Math.abs(end.y - start.y)}px`,
      margin: '0',
      boxSizing: 'border-box',
    })
    return [[child, box, unit]]
  })
}

/**
 * Draws each block `captured` had that the new view drops (`departedBlocks`) as a ghost in `layer`: where the old view
 * had it, as present as it was drawn, under copies of what it sat in up to `root`, its own blocks where they were. Each
 * leaves for the fold that now presents it (`folds`, by its `data-entity-id`), where there is one. Returns the ghosts
 * with their frames over `duration`.
 */
export function drawGhosts(
  root: Element,
  layer: HTMLElement | SVGElement,
  captured: GhostCapture,
  folds: ReadonlyMap<string, GlideBox>,
  duration: number,
  scale: {x: number; y: number},
): Ghost[] {
  const departed = departedBlocks(captured)
  if (!departed.length) return []
  const {x, y} = layer.getBoundingClientRect()
  const ground = {origin: {x, y}, scale}
  const placed: Placed[] = []
  const holders = new GhostFrames(captured, root, layer)
  const copies: (readonly [HTMLElement | SVGElement, Element])[] = []
  const ghosts = departed.flatMap(element => {
    const was = captured.boxes.get(element)
    if (!was) return []
    const ghost = copyBlock(element, was, holders, captured, ground)?.[0]
    if (!ghost) return []
    placed.push([ghost, was, scale])
    copies.push([ghost, element])
    const id = element.getAttribute('data-entity-id')
    const presence = captured.opacities.get(element) ?? 1
    const frames = departureFrames(was, id === null ? undefined : folds.get(id), duration)
    return [{element: ghost, frames: frames.map(each => ({...each, opacity: each.opacity * presence}))}]
  })
  untransform(placed)
  // Then each ghost's own blocks, read through its transform as now drawn, and then theirs.
  const children = copies.flatMap(([ghost, element]) => (holdsText(element) ? [] : placeChildren(ghost, element, captured, ground)))
  untransform(children)
  return ghosts
}
