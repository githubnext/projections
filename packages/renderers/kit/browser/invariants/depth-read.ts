// Reads from a frame what the depth rule judges (`measureDepth` in depth.ts): each card's face, and each link's drawn
// marks, as points on screen with their place in paint order and their opacity
// (docs/guides/renderer-kit-scope-switches.md#a-card-and-its-links-share-one-depth).

/** A point on screen, in CSS px. */
export type DepthPoint = [number, number]

/** A box on screen, in CSS px. */
export interface DepthRect {
  left: number
  top: number
  right: number
  bottom: number
}

/** A card as drawn: its face on screen, its place in paint order and its opacity, its ancestors' included. */
export interface DepthCard {
  id: string
  rect: DepthRect
  order: number
  opacity: number
}

/** Where one mark of a link is in paint order, its opacity, and whether it is the link's line. */
export interface DepthMark {
  order: number
  opacity: number
  line: boolean
}

/** One drawn part of a link (its `line`, `head` or `origin`) and the points on screen it covers. */
export interface DepthPart extends DepthMark {
  part: 'line' | 'head' | 'origin'
  points: DepthPoint[]
}

/** One end of a link: the point that draws it, the mark it belongs to, its card, and whether it ends on a block's tray. */
export interface DepthEnd extends DepthMark {
  end: 'from' | 'to'
  card: string
  point: DepthPoint
  block: boolean
}

/** A link between two cards (`from`, `to`), its drawn parts and ends, and the cards its line is masked out under. */
export interface DepthLink {
  name: string
  from: string
  to: string
  opacity: number
  tucked: string[]
  parts: DepthPart[]
  ends: DepthEnd[]
}

/** What the depth rule judges in one frame. */
export interface DepthFrame {
  cards: DepthCard[]
  links: DepthLink[]
}

/**
 * Reads the frame now drawn from what the renderer marks: cards (`data-projections-surface="card"`, their face the
 * `.node-surface` in them where there is one) and the links between them (`data-projections-route`, with `data-from` and
 * `data-to` naming their cards). A link's line is its `data-projections-edge="line"` path, else its first path that isn't
 * a hit target; the kit's graph canvas draws its head (`.graph-link-head[data-edge-key]`, its tip at the link's
 * `data-end`) and origin (`[data-origin-of]`) apart, and a renderer may draw its head apart as a path that starts at its
 * tip, naming the link's `data-link-key` (`data-head-of-link`); elsewhere its head is its `data-projections-edge="fill"` path, which
 * starts at its tip, and its line's start stands for its origin. What isn't visible (`visibility: hidden`) is skipped. A line the renderer masks out inside cards it tucks under
 * names them (`data-projections-tucked-under`). Runs inside the renderer's document (pass it to `evaluate`), so it must
 * stay self-contained.
 */
export function readDepth(root: Element): DepthFrame {
  /** CSS px between the points read along a link's line. */
  const spacing = 3
  const position = new Map<Node, number>()
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT)
  for (let node: Node | null = walker.currentNode, index = 0; node; node = walker.nextNode(), index++) position.set(node, index)
  // Paint order: by the z-index of the nearest element up to the root that sets one (a layer a renderer lifts over the
  // others), then by document order.
  const layerOf = (element: Element) => {
    for (let node: Element | null = element; node && node !== root; node = node.parentElement) {
      const z = Number.parseInt(getComputedStyle(node).zIndex, 10)
      if (Number.isFinite(z)) return z
    }
    return 0
  }
  const order = new Map<Element, number>()
  const rank = (element: Element) => {
    let at = order.get(element)
    if (at === undefined) {
      at = layerOf(element) * position.size + (position.get(element) ?? 0)
      order.set(element, at)
    }
    return at
  }
  const opacityOf = (element: Element) => {
    let value = 1
    for (let node: Element | null = element; node && node !== root.parentElement; node = node.parentElement) {
      value *= Number(node.getAttribute('opacity') ?? getComputedStyle(node).opacity)
    }
    return value
  }
  // What isn't drawn at all (`visibility: hidden`, as a copy drawn only to be measured is) is neither a card nor a link.
  const drawn = (element: Element) => element.checkVisibility({visibilityProperty: true})
  const cards: DepthCard[] = [...root.querySelectorAll('[data-projections-surface="card"]')]
    .filter(drawn)
    .map(element => {
      const {left, top, right, bottom} = (element.querySelector('.node-surface') ?? element).getBoundingClientRect()
      const id = element.getAttribute('data-entity-id') ?? element.getAttribute('data-graph-synthetic') ?? ''
      return {id, rect: {left, top, right, bottom}, order: rank(element), opacity: opacityOf(element)}
    })
    .filter(card => card.id !== '' && card.rect.right > card.rect.left && card.rect.bottom > card.rect.top)
  const toScreen = (element: SVGGraphicsElement, x: number, y: number): DepthPoint => {
    const matrix = element.getScreenCTM()
    if (!matrix) return [x, y]
    return [matrix.a * x + matrix.c * y + matrix.e, matrix.b * x + matrix.d * y + matrix.f]
  }
  const links = [...root.querySelectorAll('[data-projections-route]')].filter(drawn).flatMap((link): DepthLink[] => {
    const [from, to] = [link.getAttribute('data-from'), link.getAttribute('data-to')]
    if (from === null || to === null) return []
    const name = link.getAttribute('data-entity-id') ?? link.getAttribute('data-edge-key') ?? `${from} → ${to}`
    const key = link.getAttribute('data-edge-key') ?? link.getAttribute('data-link-key')
    const line =
      link.querySelector<SVGGeometryElement>('[data-projections-edge="line"]') ??
      link.querySelector<SVGGeometryElement>('path:not(.edge-hit)') ??
      undefined
    // Its head: drawn apart by the kit's canvas, else inside the link as its filled mark, whose path starts at its tip.
    const apartHead =
      key === null
        ? null
        : (root.querySelector<SVGGeometryElement>(`.graph-link-head[data-edge-key="${CSS.escape(key)}"] path`) ??
          root.querySelector<SVGGeometryElement>(`[data-head-of-link="${CSS.escape(key)}"]`))
    const head = apartHead ?? link.querySelector<SVGGeometryElement>('path[data-projections-edge="fill"]') ?? undefined
    const origin = key === null ? undefined : (root.querySelector<SVGCircleElement>(`[data-origin-of="${CSS.escape(key)}"]`) ?? undefined)
    const mark = (element: Element): DepthMark => ({order: rank(element), opacity: opacityOf(element), line: element === line})
    const parts: DepthPart[] = []
    if (line) {
      const length = line.getTotalLength()
      const count = Math.max(2, Math.ceil((length * Math.abs(line.getScreenCTM()?.a ?? 1)) / spacing))
      const points = Array.from({length: count + 1}, (_, index) => {
        const point = line.getPointAtLength((length * index) / count)
        return toScreen(line, point.x, point.y)
      })
      parts.push({part: 'line', ...mark(line), points})
    }
    const [tipX, tipY, ...rest] = link.getAttribute('data-end')?.split(',').map(Number) ?? []
    const marked =
      link instanceof SVGGraphicsElement && tipX !== undefined && tipY !== undefined && !rest.length && Number.isFinite(tipX + tipY)
        ? toScreen(link, tipX, tipY)
        : undefined
    const headTip = head?.getPointAtLength(0)
    const tip = marked ?? (head && headTip ? toScreen(head, headTip.x, headTip.y) : undefined)
    if (head) {
      const box = head.getBoundingClientRect()
      parts.push({part: 'head', ...mark(head), points: [[box.left + box.width / 2, box.top + box.height / 2], ...(tip ? [tip] : [])]})
    }
    const start = origin ? toScreen(origin, origin.cx.baseVal.value, origin.cy.baseVal.value) : undefined
    if (origin && start) parts.push({part: 'origin', ...mark(origin), points: [start]})
    // Each end, drawn by its head and origin where the canvas draws them apart, else by its line's ends.
    const lineEnds = parts.find(part => part.part === 'line')?.points
    const ends = [
      {end: 'from' as const, card: from, point: start ?? lineEnds?.[0], element: origin ?? line},
      {end: 'to' as const, card: to, point: tip ?? lineEnds?.at(-1), element: head ?? line},
    ].flatMap(({end, card, point, element}): DepthEnd[] =>
      point && element ? [{end, card, point, ...mark(element), block: link.getAttribute(`data-${end}-block`) !== null}] : [],
    )
    const tucked = (link.getAttribute('data-projections-tucked-under') ?? '').split(' ').filter(Boolean)
    return [{name, from, to, opacity: opacityOf(link), tucked, parts, ends}]
  })
  return {cards, links}
}
