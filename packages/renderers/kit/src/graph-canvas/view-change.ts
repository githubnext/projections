// A change of view of the same document (a group expanded or collapsed, or a new scope): the cards move from where they
// were to where the new layout puts them, while what only one view draws fades: out of or into the fold that stands
// for it, where it has one, and with the cards it joins, for a relationship.
import type {Point} from '../edge-arrows.js'
import type {GraphFrame, TransitionBlock, TransitionEdge, TransitionNode} from '../graph-transition.js'
import {interpolate, morphRoute, redrawPresence, routesMorph, smoothJoins} from '../graph-transition/morph.js'
import {settle, smoothstep} from '../motion.js'
import {isShown} from '../policy/emphasis.js'
import type {Spline} from '../splines.js'
import {followEndpoints} from '../follow-endpoints.js'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {
  firstFrameMix,
  movingCardLeast,
  viewChangeArrives,
  viewChangeBaseMs,
  viewChangeLeft,
  viewChangeLongestMs,
  viewChangeMsPerRootPx,
  viewChangeOpening,
  viewChangeRewired,
  viewChangeShortestMs,
} from '../constants.js'

/**
 * How far a view change is (0 to 1, the `mix` `morphFrames` draws), `elapsed` ms after its first frame of `duration`
 * (see `viewChangeDuration`): eased by `settle`, so the cards leave at once and slow to a stop where they land rather
 * than arriving at full speed. Every part of the move (places, sizes, routes and fades) reads this one value. Never
 * exactly 0: the first frame is under way.
 */
export function viewChangeMix(elapsed: number, duration: number): number {
  return Math.max(firstFrameMix, settle(elapsed / duration))
}

/**
 * How long a view change takes, ms, when its farthest card travels `travel` CSS px (see `farthestTravel`): longer the
 * farther, by the square root of the distance, so a short hop stays brisk and a whole graph rearranging doesn't fly
 * past, between `viewChangeShortestMs` and `viewChangeLongestMs`. It is fixed as the change starts: one clock.
 */
export function viewChangeDuration(travel: number): number {
  const scaled = viewChangeBaseMs + viewChangeMsPerRootPx * Math.sqrt(Math.max(0, travel))
  return Math.min(viewChangeLongestMs, Math.max(viewChangeShortestMs, scaled))
}

/**
 * How far the farthest card travels from `from` to `to` (see `morphFrames`), in CSS px at `scale`: a card both draw
 * from place to place, one opening out of a fold from the fold's card, one folding into it to the fold's card.
 */
export function farthestTravel(from: GraphFrame, to: GraphFrame, folds: ReadonlyMap<string, string>, scale: number): number {
  const before = new Map(from.nodes.map(node => [node.id, node]))
  const after = new Map(to.nodes.map(node => [node.id, node]))
  const gap = (a: Point | undefined, b: Point | undefined) => (a && b ? Math.hypot(a.x - b.x, a.y - b.y) : 0)
  const fold = (id: string, side: ReadonlyMap<string, TransitionNode>) => {
    const card = folds.get(id)
    return card === undefined ? undefined : side.get(card)
  }
  const arriving = to.nodes.map(node => gap(before.get(node.id) ?? fold(node.id, before), node))
  const leaving = from.nodes.filter(node => !after.has(node.id)).map(node => gap(node, fold(node.id, after)))
  return Math.max(0, ...arriving, ...leaving) * scale
}

/** A frame moved by `offset`, in layout units. */
export function shiftFrame(frame: GraphFrame, offset: Point): GraphFrame {
  if (!offset.x && !offset.y) return frame
  const move = <T extends Point>(point: T): T => ({...point, x: point.x + offset.x, y: point.y + offset.y})
  return {
    ...frame,
    nodes: frame.nodes.map(move),
    edges: frame.edges.map(edge => ({...edge, points: edge.points.map(move)})),
    junctions: frame.junctions.map(move),
    blocks: frame.blocks.map(move),
  }
}

/** A card's place: its centre and size, layout units. */
interface Box extends Point {
  width: number
  height: number
}

const noFolds: ReadonlyMap<string, string> = new Map()

const within = (mix: number, start: number, end: number) => smoothstep(Math.min(1, Math.max(0, (mix - start) / (end - start))))

/** How far (0 to 1) a card opening out of a fold has faded in, `mix` of the way through; one folding into it is `1 - mix`. */
export const openingPresence = (mix: number) => within(mix, viewChangeOpening.start, viewChangeOpening.end)

const between = (a: Box, b: Box, mix: number): Box => ({
  x: interpolate(a.x, b.x, mix),
  y: interpolate(a.y, b.y, mix),
  width: interpolate(a.width, b.width, mix),
  height: interpolate(a.height, b.height, mix),
})

/**
 * A point drawn against a card at `was`, carried with the card to `now`: moved as its centre moves, and the part of it
 * within the card's extent scaled with the card's size, so a route's end on the card's face stays on it.
 */
function carry(point: Point, was: Box, now: Box): Point {
  const axis = (value: number, centre: number, size: number, moved: number, resized: number) => {
    const offset = value - centre
    const half = size / 2
    const inside = Math.min(half, Math.max(-half, offset))
    const scale = size > 0 ? resized / size : 1
    return moved + inside * scale + (offset - inside)
  }
  return {x: axis(point.x, was.x, was.width, now.x, now.width), y: axis(point.y, was.y, was.height, now.y, now.height)}
}

/**
 * A route laid out between two cards where they were (`was`), drawn between them where they are now (`now`): its ends
 * carried with their cards (`carry`), the source's stub and the target's lead-in moving wholly with them and the rest
 * between them by its distance along the route (`followEndpoints`), its joins kept smooth.
 */
export function followRoute(points: Spline, was: {from: Box; to: Box}, now: {from: Box; to: Box}): Spline {
  const first = points[0],
    last = points.at(-1)
  if (!first || !last) return points
  const start = carry(first, was.from, now.from),
    end = carry(last, was.to, now.to)
  return smoothJoins(followEndpoints(points, {x: start.x - first.x, y: start.y - first.y}, {x: end.x - last.x, y: end.y - last.y}))
}

/**
 * How far a card is carried along one axis between two boxes' edges (`start` and `end` each side): both edges moving
 * the same way, by the lesser. A card that only grows or shrinks is carried nowhere.
 */
function carriedAlong(was: readonly [number, number], now: readonly [number, number]): number {
  const start = now[0] - was[0],
    end = now[1] - was[1]
  if (Math.sign(start) !== Math.sign(end)) return 0
  return Math.min(Math.abs(start), Math.abs(end))
}

/**
 * The cards a move from `from` to `to` carries from one place to another (decision 0114): drawn by both, and carried,
 * not only resized, by more than `movingCardLeast` on either axis. Fixed for the whole move, so the order they're drawn
 * in (`morphFrames`) never changes while it plays.
 */
export function movingCards(from: GraphFrame, to: GraphFrame): ReadonlySet<string> {
  const before = new Map(from.nodes.map(node => [node.id, node]))
  const edges = (node: TransitionNode, axis: 'x' | 'y') => {
    const center = node[axis],
      half = (axis === 'x' ? node.width : node.height) / 2
    return [center - half, center + half] as const
  }
  return new Set(
    to.nodes
      .filter(node => {
        const was = before.get(node.id)
        // A boundary is drawn under every card, wherever it goes.
        return (
          !node.group &&
          was !== undefined &&
          Math.max(carriedAlong(edges(was, 'x'), edges(node, 'x')), carriedAlong(edges(was, 'y'), edges(node, 'y'))) > movingCardLeast
        )
      })
      .map(node => node.id),
  )
}

/**
 * The frame `mix` (0 to 1) of the way from `from` to `to`, every part on that one clock:
 *
 * - A card both draw moves and resizes. One the move carries elsewhere (`raised`, bottom first: `movingCards` unless
 *   given) is drawn over the cards that stay, in that order for the whole move, so it passes over any it crosses
 *   rather than under them (decision 0114). So is one an earlier move raised that this one fades out.
 * - A card only `to` draws fades in where it goes, over the second half; one only `from` draws fades out where it was,
 *   over the first. Either is drawn under the cards both draw.
 * - A card that a fold stands for (`folds`, a card's ID to its fold card's, in either view) opens out of the fold's card
 *   when only `to` draws it and `from` draws the fold, moving and growing from the fold's place to its own as it fades
 *   in; when only `from` draws it and `to` draws the fold it folds back into the fold's card, the same frames backwards.
 * - A relationship both draw morphs its route with its cards; a square one moves corner by corner, or, where it can't,
 *   is drawn again (out on its old course, in on its new one; see `routesMorph`). One only one view draws keeps its route, carried with its
 *   cards wherever they are now (see `followRoute`), and fades with the card that brings or takes it, or, between two
 *   cards both views draw, at the end it arrives or the start it leaves.
 */
export function morphFrames(
  from: GraphFrame,
  to: GraphFrame,
  mix: number,
  folds: ReadonlyMap<string, string> = noFolds,
  raised: readonly string[] = [...movingCards(from, to)],
): GraphFrame {
  if (mix >= 1) return to
  const before = new Map(from.nodes.map(node => [node.id, node]))
  const after = new Map(to.nodes.map(node => [node.id, node]))
  const arriving = within(mix, viewChangeArrives, 1),
    leaving = 1 - within(mix, 0, viewChangeLeft)
  // Where a fold's card is now: moving, if both views draw it, else where the one that does draws it.
  const foldNow = (id: string): Box | undefined => {
    const was = before.get(id),
      will = after.get(id)
    if (was && will) return between(was, will, mix)
    return was ?? will
  }
  const opening = (id: string) => {
    const fold = folds.get(id)
    return fold !== undefined && before.has(fold) ? foldNow(fold) : undefined
  }
  const closing = (id: string) => {
    const fold = folds.get(id)
    return fold !== undefined && after.has(fold) ? foldNow(fold) : undefined
  }
  const moving: TransitionNode[] = [
    ...to.nodes.map(node => {
      const was = before.get(node.id)
      if (was) return {...node, ...between(was, node, mix), opacity: interpolate(was.opacity, node.opacity, mix)}
      const fold = opening(node.id)
      if (fold) return {...node, ...between(fold, node, mix), opacity: node.opacity * openingPresence(mix)}
      return {...node, opacity: node.opacity * arriving}
    }),
    ...from.nodes
      .filter(node => !after.has(node.id))
      .map(node => {
        const fold = closing(node.id)
        if (fold) return {...node, ...between(node, fold, mix), opacity: node.opacity * openingPresence(1 - mix)}
        return {...node, opacity: node.opacity * leaving}
      }),
  ].filter(node => isShown(node.opacity))
  const persists = (id: string) => before.has(id) && after.has(id)
  const carried = new Set(raised)
  const atop = new Map(raised.map((id, index) => [id, index]))
  // A card only one view draws passes under those both draw, in the drawing's order, so one opening out of a fold far
  // from where it goes never covers a card the person is reading on its way. One both draw that the move carries
  // elsewhere passes over the rest (decision 0114).
  const nodes = [
    ...moving.filter(node => !persists(node.id) && !carried.has(node.id)),
    ...moving.filter(node => persists(node.id) && !carried.has(node.id)),
    ...moving.filter(node => carried.has(node.id)).toSorted((a, b) => (atop.get(a.id) ?? 0) - (atop.get(b.id) ?? 0)),
  ]
  const drawn = new Map(nodes.map(node => [node.id, node]))
  const blocksBefore = new Map(from.blocks.map(block => [block.key, block]))
  const kept = new Set(to.blocks.map(block => block.key))
  const placed = [
    ...to.blocks.map(block => {
      const old = blocksBefore.get(block.key)
      if (!old) return {...block, opacity: block.opacity * arriving}
      return {...block, ...between(old, block, mix), opacity: interpolate(old.opacity, block.opacity, mix)}
    }),
    ...from.blocks.filter(block => !kept.has(block.key)).map(block => ({...block, opacity: block.opacity * leaving})),
  ]
  const blocks = placed.filter(block => isShown(block.opacity))
  // A relationship of a block's card ends on the block's tray (see `edgeEnd`): its route is carried with the tray.
  const trays = (all: readonly TransitionBlock[]) => new Map(all.flatMap(block => block.members.map(id => [id, block] as const)))
  const trayNow = new Map(blocks.map(block => [block.key, block])),
    trayBefore = trays(from.blocks),
    trayAfter = trays(to.blocks)
  // How present a card is now, of how present it is in the view a relationship's route was laid out in.
  const presence = (now: TransitionNode, laid: TransitionNode) => (laid.opacity > 0 ? Math.min(1, now.opacity / laid.opacity) : 1)
  // A relationship only one view draws (`laid`, the cards there), carried with its cards and faded with them.
  const follow = (
    edge: TransitionEdge,
    laid: ReadonlyMap<string, TransitionNode>,
    laidTrays: ReadonlyMap<string, TransitionBlock>,
    rewired: number,
  ): TransitionEdge | undefined => {
    const source = drawn.get(edge.fromId),
      target = drawn.get(edge.toId),
      wasSource = laid.get(edge.fromId),
      wasTarget = laid.get(edge.toId)
    if (!source || !target || !wasSource || !wasTarget) return undefined
    const present =
      persists(edge.fromId) && persists(edge.toId) ? rewired : Math.min(presence(source, wasSource), presence(target, wasTarget))
    // An end on a tray where the route was laid is carried with the tray now, else with its card, and is as present as
    // the tray is, of how present it was there: none once the tray is gone.
    const end = (id: string, card: Box, wasCard: Box) => {
      const tray = laidTrays.get(id)
      if (!tray) return {was: wasCard, now: card, shown: 1}
      const now = trayNow.get(tray.key)
      return {was: tray, now: now ?? tray, shown: now && tray.opacity > 0 ? Math.min(1, now.opacity / tray.opacity) : 0}
    }
    const start = end(edge.fromId, source, wasSource),
      finish = end(edge.toId, target, wasTarget)
    return {
      ...edge,
      points: followRoute(edge.points, {from: start.was, to: finish.was}, {from: start.now, to: finish.now}),
      opacity: edge.opacity * present * Math.min(start.shown, finish.shown),
    }
  }
  const edgesBefore = new Map(from.edges.map(edge => [edge.key, edge]))
  const edgesAfter = new Set(to.edges.map(edge => edge.key))
  const edges: TransitionEdge[] = [
    ...to.edges.map(edge => {
      const was = edgesBefore.get(edge.key)
      if (was === undefined || was.points.length === 0 || edge.points.length === 0) {
        return follow(edge, after, trayAfter, within(mix, viewChangeRewired, 1))
      }
      if (routesMorph(was.points, edge.points)) {
        return {...edge, points: morphRoute(was.points, edge.points, mix), opacity: interpolate(was.opacity, edge.opacity, mix)}
      }
      // A square route no corner-by-corner morph carries is drawn again: out on its old course, then in on its new one,
      // each carried with its cards.
      return showsAfter(mix) ? follow(edge, after, trayAfter, redrawPresence(mix)) : follow(was, before, trayBefore, redrawPresence(mix))
    }),
    ...from.edges
      .filter(edge => !edgesAfter.has(edge.key))
      .map(edge => follow(edge, before, trayBefore, within(1 - mix, viewChangeRewired, 1))),
  ].filter((edge): edge is TransitionEdge => edge !== undefined && isShown(edge.opacity))
  return {nodes, edges, junctions: [], blocks, width: to.width, height: to.height}
}
