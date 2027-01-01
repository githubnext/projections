// The graph canvas's edge labels (#739): its links labelled by the kit's rule (`kindsAmbiguous`), each labelled pair
// merged into one route, and the labels placed.
import {declaredKindLabels, edgeLabels, type EdgeLabel, type LabeledEdge} from '../../graph-canvas/edge-labels.js'
import {
  canvasTextMeasure,
  canvasTextScale,
  endpointHidden,
  placeEdgeLabels,
  type LabelBox,
  type PlacedEdgeLabel,
  type PillAlong,
} from '../../graph-canvas/edge-label-placement.js'
import {cardBox, drawnEdge, edgeEnd} from '../../graph-canvas/edges.js'
import {shareAlong} from '../../graph-canvas/route-share.js'
import {crossedCards} from '../../surfaces.js'
import {obstacleOpacity} from '../../constants/react.js'
import {positionTolerance} from '../../constants.js'
import {cardBorderOutset, type BorderWidths} from '../../border.js'
import {interpolateSpline, type Spline} from '../../splines.js'
import {squareMorph} from '../../graph-transition/morph.js'
import type {GraphFrame, GraphTransition, TransitionBlock, TransitionNode} from '../../graph-transition.js'
import type {ComparisonModel} from '../../model.js'
import {drawnLinks, type DrawnLink} from './graph-link.js'
import {separateFallbacks} from './fallback-ports.js'
import type {Drawing} from './drawing.js'

/** What the canvas draws for its edge labels: its links (each labelled pair merged into one), and the labels placed and left out. */
export interface LabeledLinks {
  links: DrawnLink[]
  placed: (PlacedEdgeLabel & {center: PlacedEdgeLabel['centre']})[]
  hidden: EdgeLabel[]
  /**
   * Each label's opacity, by its key: the least present relationship's between its two cards, so it fades in and out with
   * the ambiguity it answers.
   */
  opacities: ReadonlyMap<string, number>
}

/** A box from its centre and size, as a node or tray gives it. */
function centredBox(item: {x: number; y: number; width: number; height: number}): LabelBox {
  return {x: item.x - item.width / 2, y: item.y - item.height / 2, width: item.width, height: item.height}
}

/** What `labelLinks` reads of the canvas. */
export interface LabelContext {
  /** Whether a comparison is drawn, whose labels take their relationships' change hues as they are highlighted. */
  comparing: boolean
  model: Pick<ComparisonModel, 'relationships' | 'entityRow' | 'before' | 'after'>
  nodes: readonly TransitionNode[]
  nodeById: ReadonlyMap<string, TransitionNode>
  blocks: readonly TransitionBlock[]
  blockOf: ReadonlyMap<string, TransitionBlock>
  borders: BorderWidths
  /** Labels left out throughout the transition (`endpointHidden`), or the move between views (`moveLabels`). */
  hidden?: ReadonlySet<string> | undefined
  /** Labels shown throughout the move between views (`moveLabels`): drawn on one arrow with room or not. */
  kept?: ReadonlySet<string> | undefined
  /** How far along its arrow each kept label's pill is drawn, and how far it hangs off it (`MoveLabels.along`). */
  pinned?: ReadonlyMap<string, PillAlong> | undefined
  /** The drawing's bounds, which a pill lies wholly inside (`EdgeLabelObstacles.frame`). */
  frame?: LabelBox | undefined
  /** Labels hung at either end of the transition (`transitionHung`), which hang wherever they can between. */
  hung?: ReadonlySet<string> | undefined
}

/**
 * The kinds of the relationships drawn in a frame between each pair of cards (as `JSON.stringify([from, to])`): those
 * shown at all, so a pair is labelled only while its kinds are drawn together (a wait that arrives later labels its pair
 * as it arrives, and none at the end it is absent from).
 */
function drawnKindsBetween(links: readonly DrawnLink[]): Map<string, Set<string>> {
  const kinds = new Map<string, Set<string>>()
  for (const {edge, relationship} of links) {
    const pair = JSON.stringify([edge.fromId, edge.toId])
    kinds.set(pair, (kinds.get(pair) ?? new Set()).add(relationship.kind))
  }
  return kinds
}

/**
 * One route drawn `weight` of the way toward another: corner by corner where both are square and line up
 * (`squareMorph`), so a member arriving or leaving never cuts the arrow's quarter turns; point by point otherwise.
 */
function towardRoute(from: Spline, to: Spline, weight: number): Spline {
  const square = squareMorph(from, to)
  return square ? square.at(weight) : interpolateSpline(from, to, weight)
}

/** Routes in turn, each drawn toward by `weight` of the way (by `toward`): with every weight 1, the last route. */
function foldRoutes(routes: readonly {points: Spline; weight: number}[], toward = towardRoute): Spline | undefined {
  let route: Spline | undefined
  for (const {points, weight} of routes) route = route === undefined ? points : toward(route, points, weight)
  return route
}

/** Whether a route is one straight run across or along the page: every point on the line between its ends. */
function straightAcrossOrAlong(route: Spline): boolean {
  const start = route[0],
    end = route.at(-1)
  if (!start || !end) return false
  const along = Math.abs(end.x - start.x) <= positionTolerance ? 'x' : 'y'
  if (along === 'y' && Math.abs(end.y - start.y) > positionTolerance) return false
  return route.every(point => Math.abs(point[along] - start[along]) <= positionTolerance)
}

/**
 * One route for relationships merged into one arrow, drawn as the kit draws routes: the `choice`th of its candidates,
 * which are, in turn, where their routes in full average to one straight run across or along the page (two mirrored S's
 * into ports side by side), that run; then each member's own route, from the carrier's (the last) back. Never an average
 * of two that would be neither, its turns no quarter turns. Undefined past the last candidate. While one arrives or
 * leaves, the arrow draws from each route in turn by how present its relationship is toward that route by the least
 * present, so it moves without a jump and settles on it once all are drawn.
 */
function weightedRoute(routes: readonly {points: Spline; weight: number}[], choice = 0): Spline | undefined {
  const present = foldRoutes(routes)
  const average = foldRoutes(
    routes.map(({points}, index) => ({points, weight: 1 / (index + 1)})),
    interpolateSpline,
  )
  if (!present || !average) return present
  const candidates = [...(straightAcrossOrAlong(average) ? [average] : []), ...routes.map(({points}) => points).toReversed()]
  const settled = candidates[choice]
  if (!settled) return undefined
  return towardRoute(present, settled, Math.min(...routes.map(({weight}) => weight)))
}

/**
 * A label's relationships drawn as one arrow: the carrier on their route (`choice` picks whose, see `weightedRoute`), and
 * the others on it too, under it. None when that route would cross a card their own routes go round (routes round
 * opposite sides of a card average through it): they keep their own routes, as a label with no room does.
 */
function mergedLinks(label: EdgeLabel, byKey: ReadonlyMap<string, DrawnLink>, context: LabelContext, choice = 0): DrawnLink[] {
  const {nodeById, blockOf} = context
  const link = byKey.get(label.key)
  const from = link && nodeById.get(link.edge.fromId)
  const to = link && nodeById.get(link.edge.toId)
  const members = label.members.flatMap(member => byKey.get(member) ?? [])
  // The carrier last, so the arrow takes its route.
  const ordered = [...members.filter(member => member !== link), ...members.filter(member => member === link)]
  const points = weightedRoute(
    ordered.map(member => ({points: member.edge.points, weight: member.edge.opacity})),
    choice,
  )
  if (!link || !from || !to || !points) return []
  const crossed = new Set(members.flatMap(member => member.crosses))
  const obstacles = context.nodes.filter(node => !node.group && node.opacity > obstacleOpacity)
  const crosses = crossedCards(points, obstacles, [from.id, to.id])
  // A label a move keeps stays on one arrow, which may pass over a card for a frame as the cards move.
  if (!context.kept?.has(label.key) && crosses.some(card => !crossed.has(card))) return []
  const ends = [edgeEnd(from, blockOf.get(from.id)), edgeEnd(to, blockOf.get(to.id))] as const
  const arrow = drawnEdge({points}, ...ends, cardBorderOutset(context.borders))
  // The arrow is as present as its most present relationship, so one leaving never fades one that stays, and as
  // highlighted as its most highlighted, so it lights up in each one's comparison step, not only the carrier's.
  const opacity = Math.max(...members.map(member => member.edge.opacity))
  const strongest = members.reduce((most, member) => (member.emphasis > most.emphasis ? member : most), link)
  const carrier: DrawnLink = {
    ...link,
    edge: {...link.edge, opacity},
    emphasis: strongest.emphasis,
    paint: strongest.paint,
    // Its tooltip and accessible name name every relationship it draws.
    name: members.map(member => member.name).join('; '),
    arrow,
    crosses,
    // Only an arrow that draws more than one relationship offers them to choose from; one that draws one (a lone kind's
    // label, beside its pair's other arrow) is inspected directly, as any other arrow is.
    ...(members.length > 1 ? {members: members.map(member => ({id: member.edge.id, name: member.name}))} : {}),
  }
  // Each other relationship keeps its own element on the route, so its selection, hover and annotations find it, drawn
  // in the arrow's paint, so what they share (the origin dot) is drawn as the arrow is.
  const others = members
    .filter(member => member !== link)
    .map(member => ({...member, arrow, paint: carrier.paint, emphasis: carrier.emphasis, mergedInto: label.key}))
  return [...others, carrier]
}

/**
 * The links labelled by the kit's rule (`edgeLabels` on the links shown, then `placeEdgeLabels` against the shown
 * cards, trays and boundary outlines): each labelled pair is drawn as one arrow on a route between theirs, its
 * carrier's (`EdgeLabel.key`), which names all of them and lets each be inspected (`DrawnLink.members`), with the
 * others' elements under it. A label with no room on that route tries each other member's route in turn; one with room
 * on none keeps its relationships' own routes, and the rest are placed again against them, so a hidden label never
 * leaves an arrow whose kinds nothing names. A label is as present as the least
 * present relationship between its cards (`LabeledLinks.opacities`). With no pair to label, the links are drawn as
 * they are.
 */
export function labelLinks(links: readonly DrawnLink[], context: LabelContext): LabeledLinks {
  const {model} = context
  const shownLinks = links.filter(link => link.edge.opacity > 0)
  const between = drawnKindsBetween(shownLinks)
  const edges: LabeledEdge[] = shownLinks.map(({edge, relationship, change, emphasis}) => ({
    key: edge.key,
    fromId: edge.fromId,
    toId: edge.toId,
    kind: relationship.kind,
    change,
    emphasis,
  }))
  const {labels} = edgeLabels(edges, {
    comparing: context.comparing,
    kindsBetween: (from, to) => between.get(JSON.stringify([from, to]))?.size ?? 0,
    kindLabel: declaredKindLabels(model),
  })
  if (!labels.length) return {links: [...links], placed: [], hidden: [], opacities: new Map()}
  const byKey = new Map(links.map(link => [link.edge.key, link]))
  // Every label of a pair fades with the pair's least present relationship: the ambiguity they answer.
  const pairOpacity = new Map<string, number>()
  for (const {edge} of shownLinks) {
    const pair = JSON.stringify([edge.fromId, edge.toId])
    pairOpacity.set(pair, Math.min(pairOpacity.get(pair) ?? 1, edge.opacity))
  }
  const opacities = new Map(
    labels.map(label => {
      const edge = byKey.get(label.key)?.edge
      return [label.key, edge ? (pairOpacity.get(JSON.stringify([edge.fromId, edge.toId])) ?? 0) : 0]
    }),
  )
  const shown = context.nodes.filter(node => node.opacity > 0)
  const obstacles = {
    cards: [...shown.filter(node => !node.group).map(cardBox), ...context.blocks.map(centredBox)],
    outlines: shown.filter(node => node.group).map(centredBox),
    measure: canvasTextMeasure(),
    scale: canvasTextScale(),
    ...(context.hidden ? {hidden: context.hidden} : {}),
    ...(context.kept ? {kept: context.kept} : {}),
    ...(context.pinned ? {pinned: context.pinned} : {}),
    ...(context.hung ? {hung: context.hung} : {}),
    ...(context.frame ? {frame: context.frame} : {}),
  }
  // Placed against the routes drawn; each round moves the labels that found no room (or whose arrow would cross a card)
  // to their next member's route, or, with none left, leaves them out, their relationships then keeping their own
  // routes, until every label left has room. Each round moves or leaves out one at least, so it ends.
  const unmerged = new Set<string>()
  // Which candidate route each label's arrow takes (see `weightedRoute`): the first, until it has no room there. There
  // is one for each member, and one more where their routes average to a straight run.
  const choices = new Map<string, number>()
  const nextRoute = (label: EdgeLabel) => {
    const next = (choices.get(label.key) ?? 0) + 1
    if (next <= label.members.length) choices.set(label.key, next)
    else unmerged.add(label.key)
  }
  for (;;) {
    const merging = labels.filter(label => !unmerged.has(label.key))
    const groups = merging.map(label => mergedLinks(label, byKey, context, choices.get(label.key) ?? 0))
    // A label that can't be drawn as one arrow tries its next member's route, else keeps its relationships' own routes,
    // as one with no room does.
    const apart = merging.filter((_, index) => (groups[index] ?? []).length === 0)
    if (apart.length) {
      for (const label of apart) nextRoute(label)
      continue
    }
    // The relationships drawn as one arrow, which their own routes give way to.
    const replaced = new Set(groups.flat().map(link => link.edge.key))
    const merged = groups.flat()
    // A label's relationships drawn apart again (no room for it) each take a port of their own (`separateFallbacks`).
    const drawn = separateFallbacks(
      [
        ...merged.filter(link => link.mergedInto),
        ...links.filter(link => !replaced.has(link.edge.key)),
        ...merged.filter(link => !link.mergedInto),
      ],
      labels.filter(label => unmerged.has(label.key)),
      context,
    )
    const routes = new Map(drawn.map(link => [link.edge.key, link.arrow.shaft]))
    const {placed, hidden} = placeEdgeLabels(
      merging.flatMap(label => {
        const route = routes.get(label.key)
        return route ? [{label, route}] : []
      }),
      {...obstacles, lines: routes},
    )
    if (!hidden.length) return {links: drawn, placed, hidden: labels.filter(label => unmerged.has(label.key)), opacities}
    for (const label of hidden) nextRoute(label)
  }
}

/** What a transition's endpoint layouts settle for its frames (`transitionHidden`, `transitionHung`). */
interface TransitionEnds {
  hidden: Set<string>
  hung: Set<string>
}

/** Each transition's ends as placed (`TransitionEnds`), with the inputs they were placed for. */
const endpointCache = new WeakMap<GraphTransition, {inputs: readonly unknown[]; ends: TransitionEnds}>()

/**
 * The labels left out throughout an animated transition: those with no room at either endpoint layout
 * (`endpointHidden`), so a label never appears and vanishes while cards reflow between them.
 */
export function transitionHidden(transition: GraphTransition, context: EndContext): Set<string> {
  return transitionEnds(transition, context).hidden
}

/**
 * The labels hung from their arrows (`PlacedEdgeLabel.hang`) at either end of an animated transition that can hang,
 * with room, at both: in every frame of it each hangs (`EdgeLabelObstacles.hung`), so it never hops between centered
 * and hung while cards reflow.
 */
export function transitionHung(transition: GraphTransition, context: EndContext): Set<string> {
  return transitionEnds(transition, context).hung
}

/** A transition's endpoint layouts, placed once for it and the inputs that place them (`TransitionEnds`). */
function transitionEnds(
  transition: GraphTransition,
  context: Omit<LabelContext, 'nodes' | 'nodeById' | 'blocks' | 'blockOf' | 'hidden'> & {
    drawing: Drawing
    labelsIn: Parameters<typeof drawnLinks>[3]
  },
): TransitionEnds {
  // The ends don't change as the transition plays: placed once for it and the inputs that place them, not every frame.
  const {model, labelsIn, borders, frame} = context
  const inputs = [model, labelsIn, borders.normal, borders.strong, frame?.x, frame?.y, frame?.width, frame?.height]
  const cached = endpointCache.get(transition)
  if (cached?.inputs.length === inputs.length && cached.inputs.every((input, index) => input === inputs[index])) return cached.ends
  const placed = [0, 1].map(progress => labeledAt(transition(progress), context))
  // Hung at either end, then kept only if hanging there leaves it room at both (never crowded at rest).
  const tried = new Set(placed.flatMap(end => end.placed.filter(pill => pill.hang > 0).map(pill => pill.label.key)))
  const hanging = tried.size ? [0, 1].map(progress => labeledAt(transition(progress), {...context, hung: tried})) : []
  const crowded = new Set(hanging.flatMap(end => end.placed.filter(pill => pill.crowded).map(pill => pill.label.key)))
  const ends = {hidden: endpointHidden(placed), hung: new Set([...tried].filter(key => !crowded.has(key)))}
  endpointCache.set(transition, {inputs, ends})
  return ends
}

/** What `transitionHidden` and `moveLabels` read of the canvas. */
type EndContext = Omit<LabelContext, 'nodes' | 'nodeById' | 'blocks' | 'blockOf' | 'hidden'> & {
  drawing: Drawing
  labelsIn: Parameters<typeof drawnLinks>[3]
}

/** A frame's labels, placed as it is drawn. */
function labeledAt(frame: GraphFrame, context: EndContext): LabeledLinks {
  const nodeById = new Map(frame.nodes.map(node => [node.id, node]))
  const blockOf = new Map(frame.blocks.flatMap(block => block.members.map(id => [id, block] as const)))
  const edges = frame.edges.filter(edge => !edge.containment && nodeById.has(edge.fromId) && nodeById.has(edge.toId))
  const links = drawnLinks(edges, nodeById, context.drawing, context.labelsIn, context.borders, blockOf)
  return labelLinks(links, {...context, nodes: frame.nodes, nodeById, blocks: frame.blocks, blockOf})
}

/**
 * The labels a move between views settles (`moveLabels`): those left out throughout (`hidden`), those drawn throughout
 * (`kept`), and where along its arrow each kept pill sits as the move starts, where it was placed (`from`), and as it
 * lands (`to`): as shares of the arrow's length (`shareAlong`), and how far it hangs off it (`PillAlong`).
 */
export interface MoveLabels {
  hidden: Set<string>
  kept: Set<string>
  /** The labels placed where the move lands, which it keeps whatever the view it leaves drew. */
  landed: Set<string>
  along: Map<string, {from: PillAlong | undefined; to: PillAlong | undefined}>
}

/**
 * Where along its arrow each placed pill sits, by its label's key: its anchor's share of the arrow's length, and how far
 * it hangs off it (`PillAlong`).
 */
export function pillShares(labelled: LabeledLinks): Map<string, PillAlong> {
  const routes = new Map(labelled.links.map(link => [link.edge.key, link.arrow.shaft]))
  const shares = new Map<string, PillAlong>()
  for (const {label, anchor, hang} of labelled.placed) {
    const route = routes.get(label.key)
    if (route) shares.set(label.key, {share: shareAlong(route, anchor), hang})
  }
  return shares
}

/** `moveLabels`' answer for each move's first frame, with the frame it ends on and the inputs it was placed for. */
const moveCache = new WeakMap<GraphFrame, {inputs: readonly unknown[]; labels: MoveLabels}>()

/**
 * The labels a move between two views (`from`, the view it leaves, and `to`, the one it lands on) settles once for its
 * frames, so none blinks out and back as room opens and closes while the cards move. Where it lands decides: a label
 * left out there is left out throughout (`hidden`), and one placed there is drawn throughout (`kept`), on one arrow,
 * with room or not; so is one only the view it leaves draws, until it fades with its relationships. Each label then
 * changes at most once in the move, as it starts.
 */
export function moveLabels(from: GraphFrame, to: GraphFrame, context: EndContext): MoveLabels {
  const {model, labelsIn, borders, frame, hung} = context
  const inputs = [to, model, labelsIn, borders.normal, borders.strong, frame?.x, frame?.y, frame?.width, frame?.height, hung]
  const cached = moveCache.get(from)
  if (cached?.inputs.length === inputs.length && cached.inputs.every((input, index) => input === inputs[index])) return cached.labels
  const [leaving, landing] = [labeledAt(from, context), labeledAt(to, context)]
  const hidden = endpointHidden([landing])
  const landed = new Set(landing.placed.map(({label}) => label.key))
  const left = leaving.placed.map(({label}) => label.key).filter(key => !hidden.has(key))
  const kept = new Set([...landed, ...left])
  const [starts, lands] = [pillShares(leaving), pillShares(landing)]
  const along = new Map([...kept].map(key => [key, {from: starts.get(key), to: lands.get(key)}]))
  const labels = {hidden, kept, landed, along}
  moveCache.set(from, {inputs, labels})
  return labels
}
