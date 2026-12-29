// How a new view of the same document moves from the old one: the frames between them, and where the activated card was.
import {useEffect, useLayoutEffect, useMemo, useState, type RefObject} from 'react'
import {useMachine} from '@githubnext/projections-machine/react'
import type {GraphFrame, GraphTransition} from '../../graph-transition.js'
import type {Point} from '../../edge-arrows.js'
import {farthestTravel, morphFrames, shiftFrame, viewChangeDuration, viewChangeMix} from '../../graph-canvas/view-change.js'
import type {Bounds} from './framing.js'
import type {GraphAnchor} from './props.js'
import {keptCard, keptThrough} from './kept-cards.js'
import {foldTravelers, raisedCards} from './moving-cards.js'
import type {HeldScale} from '../../zoom.js'
import {noCardsInView, useCardsInView} from './cards-in-view.js'
import {viewMorphLeastFrames} from '../../constants.js'
import {relayoutWaitMachine, relayoutWaitStart} from './relayout-wait.js'

/** The scope key while the host hasn't said what it shows. */
export const provisional = 'provisional'

/**
 * What was drawn last: the transition and the frame it was at, where it was framed and at what scale, and the cards
 * folds stood for (`folds`, see `foldsOf`).
 */
export interface Drawn {
  transition: GraphTransition
  target: GraphFrame
  bounds: Bounds
  scale: number
  folds: ReadonlyMap<string, string>
}

/** A card's top left corner, layout units. */
export const corner = (node: {x: number; y: number; width: number; height: number}): Point => ({
  x: node.x - node.width / 2,
  y: node.y - node.height / 2,
})

/**
 * What `useViewChange` hands `useAnchoredScroll`: the card in the activated one's place, and where the activated one
 * was in the drawing as drawn, CSS px from its layout origin; it was on screen there, from the drawing's origin then.
 */
export interface ViewChange {
  to: string
  at: Point
}

/**
 * The cards a frame's folds stand for, each to its fold's card: the members of the Changes scope's neighbour groups
 * (`ScopeView.groups`), and what a card drawn presents (`GraphCanvasProps.aliases`, a closed fold of mass changes, say).
 * A view change opens them out of the fold, or folds them into it (see `morphFrames`).
 */
export function foldsOf(
  frame: GraphFrame,
  groups: ReadonlyMap<string, {members: readonly string[]}> | undefined,
  aliases: ((id: string) => readonly string[] | undefined) | undefined,
): ReadonlyMap<string, string> {
  const folds = new Map<string, string>()
  for (const [card, group] of groups ?? []) for (const member of group.members) folds.set(member, card)
  if (aliases) for (const node of frame.nodes) for (const member of aliases(node.id) ?? []) folds.set(member, node.id)
  return folds
}

/**
 * What was drawn last as a move under way leaves it to the move that replaces it (the scope laid out again mid-move):
 * with the cards that move's folds stand for (`folds`), which the frame drawn may not show yet, so they still open out
 * of their fold rather than fading in where they land.
 */
export function drawnMidMove(last: Drawn, folds: ReadonlyMap<string, string>): Drawn {
  return {...last, folds: new Map([...folds, ...last.folds])}
}

/** No card moving: a view at rest. */
const noneMoving: ReadonlySet<string> = new Set()

/** A move from one view's frame to another's: the frame it starts from, the layout it ends on, how far along it is. */
interface Morph {
  from: GraphFrame
  to: GraphTransition
  mix: number
  /** The cards folds stand for in either view (see `foldsOf`), which open out of and fold into them. */
  folds: ReadonlyMap<string, string>
  /** How long it takes, ms: longer the farther its farthest card travels (see `viewChangeDuration`). */
  ms: number
  /** The cards it carries elsewhere, drawn over the rest, bottom first (see `raisedCards`). */
  raised: readonly string[]
}

/**
 * A new view of the same document laid out after the person activated a card (`anchor`, see `GraphAnchor`) or chose
 * another scope: keeps the drawn scale (`hold`, for `useGraphZoom`), notes where the card that stays was drawn
 * (`change`, for `useAnchoredScroll`), and returns the frames that move the cards there from the old view, which may
 * reach outside the new view's bounds while they move (`overflow`). A new scope keeps in place the first card in view
 * both scopes draw (see `keptCard`), changed ones first, so what the person was looking at stays where it was
 * while the rest of the scope arrives or leaves around it, rather than the view moving to another part of the drawing.
 * Without either, or for the first view, it returns `target`. While it moves, `leaving` is the frame it moves from and `mix` how far along it is. `last` is what the previous render drew; `folds` are the
 * cards the new view's folds stand for (see `foldsOf`); `stale` says the layout drawn waits for one of newer props (see
 * `LaidOutGraphProps.stale`). The cards in view are read from the drawing once it rests.
 */
export function useViewChange(
  scrollerRef: RefObject<HTMLDivElement | null>,
  last: Drawn | undefined,
  anchor: GraphAnchor | undefined,
  transition: GraphTransition,
  target: GraphFrame,
  reducedMotion: boolean,
  scopeKey: string,
  folds: ReadonlyMap<string, string>,
  stale: boolean,
) {
  // The cards in view as the person last saw it at rest, best first (see `useCardsInView`).
  const [inView, setInView] = useState(noCardsInView)
  const [used, setUsed] = useState<GraphAnchor>()
  const [held, setHeld] = useState<HeldScale>()
  const [change, setChange] = useState<ViewChange>()
  const [scope, setScope] = useState({key: scopeKey, rescoped: false})
  const [morph, setMorph] = useState<Morph>()
  // Whether a layout of the scope a move heads to was asked for during it (`stale` while it moved): that one moves on
  // from the frame drawn even when it lands after the move has (see `retargeted`).
  const [wait, send] = useMachine(relayoutWaitMachine, {state: relayoutWaitStart})
  // The frame drawn last: its target, or a step of the move to it.
  const previous =
    last &&
    (morph?.to === last.transition && morph.mix < 1
      ? morphFrames(morph.from, last.target, morph.mix, morph.folds, morph.raised)
      : last.target)
  const relaid = last !== undefined && previous !== undefined && last.transition !== transition
  // The folds of both views: a card opens out of the old view's fold, or folds into the new one's.
  const bothFolds = (drawn: Drawn) => (drawn.folds.size ? new Map([...drawn.folds, ...folds]) : folds)
  // A move from `from` to the new view at the scale drawn, as long as its farthest card's travel takes.
  const moveFrom = (from: GraphFrame, drawn: Drawn): Morph => {
    const opened = bothFolds(drawn)
    // A move that replaces one under way keeps what that one drew on top there, so no card changes places mid-move.
    const under = morph && morph.mix < 1 ? morph.raised : []
    return {
      from,
      to: transition,
      mix: 0,
      folds: opened,
      ms: viewChangeDuration(farthestTravel(from, target, opened, drawn.scale)),
      raised: raisedCards(from, target, under),
    }
  }
  // Moves from the old view with the card `from` was staying where `to` is now (both, for a new scope): that card stays
  // put on screen while the rest move. Whether the card is in both frames.
  const keep = (drawn: Drawn, was: GraphFrame, from: string, to: string) => {
    const before = was.nodes.find(node => node.id === from)
    const now = target.nodes.find(node => node.id === to)
    if (!before || !now) return false
    const start = corner(before),
      end = corner(now)
    setChange({to, at: {x: (start.x - drawn.bounds.minX) * drawn.scale, y: (start.y - drawn.bounds.minY) * drawn.scale}})
    // The old view, moved so the card that stays is where it is now: it stays put while the rest move.
    const shifted = shiftFrame(was, {x: end.x - start.x, y: end.y - start.y})
    setMorph(reducedMotion ? undefined : moveFrom(shifted, drawn))
    return true
  }
  // Whether this new view moves from the activated card's place (below), which a new scope it brings keeps.
  let anchored = false
  if (relaid && anchor && anchor !== used) {
    setUsed(anchor)
    setHeld({key: anchor, scale: last.scale, below: true})
    anchored = keep(last, previous, anchor.from, anchor.to)
  }
  // A new scope lays the document out again: the cards move from the old layout to the new one, those it adds or leaves
  // out fading in or out, rather than jumping, and the card in view both draw stays where it is. The layout arrives
  // after the scope does (it's laid out in the background), so the change waits for it. A new scope the person brought
  // by activating a card (a neighbour group opening, say) moves as that activation does, the card staying in its place.
  let scoped = scope.key === scopeKey ? scope : {key: scopeKey, rescoped: scope.key !== provisional}
  if (relaid && scoped.rescoped) {
    scoped = {...scoped, rescoped: false}
    const stays = anchored ? undefined : keptCard(inView, previous, target)
    const kept = stays !== undefined && keep(last, previous, stays, stays)
    // At the scale drawn, even below the new scope's fit, so the card that stays keeps its size too.
    if (kept) setHeld({key: {scope: scopeKey}, scale: last.scale, below: true})
    else if (!anchored) {
      // No card stays: an earlier move's hold would otherwise undo a zoom the person chose since, as the new fit arrives,
      // and its anchor would pin a card a relayout of this move must not keep.
      setHeld(undefined)
      setChange(undefined)
      if (!reducedMotion) setMorph(moveFrom(previous, last))
    }
  }
  // The scope a move is heading to laid out again mid-move (its cards measured for it, say), with no new move started
  // here (an activation's, above): the move goes on to the new layout from the frame drawn now, so a card the new layout
  // places elsewhere carries on from where it is, and the card kept in place is anchored there again (`change`), rather
  // than the move ending in a frame with the new layout drawn at rest. So does a layout asked for mid-move that lands
  // once the move has (`wait`: laid out more slowly than the rest of the move took, on a busy machine), from where the
  // move landed, rather than being drawn at once.
  const retargeted =
    relaid &&
    !anchored &&
    !scope.rescoped &&
    scope.key === scopeKey &&
    morph?.to === last.transition &&
    (morph.mix < 1 || (wait.kind === 'awaiting' && wait.to === last.transition))
  if (retargeted) {
    const drawn = drawnMidMove(last, morph.folds)
    const stays = keptThrough(previous, change, used)
    const kept = stays !== undefined && keep(drawn, previous, stays.from, stays.to)
    if (!kept) setMorph(reducedMotion ? undefined : moveFrom(previous, drawn))
  }
  if (scoped !== scope) setScope(scoped)
  const moving = morph?.to === transition && morph.mix < 1
  // A layout landing ends a wait before the move it starts begins one.
  useLayoutEffect(() => send({type: 'laid'}), [transition, send])
  useLayoutEffect(() => {
    if (!moving) send({type: 'landed'})
    else {
      send({type: 'moving', to: transition})
      if (stale) send({type: 'asked'})
    }
  }, [moving, stale, transition, send])
  const frame = moving ? morphFrames(morph.from, target, morph.mix, morph.folds, morph.raised) : target
  const moved = morph?.from
  // The cards the move carries elsewhere, drawn over the rest with their links (decision 0114): fixed for the move.
  const raised = morph?.raised
  const carried = useMemo(() => (moving && raised ? new Set(raised) : noneMoving), [moving, raised])
  const opened = morph?.folds
  const folding = useMemo(
    () => (moving && moved && opened ? foldTravelers(moved, target, opened) : noneMoving),
    [moving, moved, target, opened],
  )
  const duration = morph?.ms
  useCardsInView(scrollerRef, scopeKey, transition, target, moving, setInView)
  useEffect(() => {
    const view = scrollerRef.current?.ownerDocument.defaultView
    if (!moved || !view || duration === undefined) return undefined
    // A slow frame advances the move by at most its `viewMorphLeastFrames`th, so it still moves over several painted
    // frames on a machine that paints few, rather than skipping most of the way in one.
    const most = duration / viewMorphLeastFrames
    let previousTick: number | undefined
    let elapsed = 0
    let request = 0
    const tick = (time: number) => {
      elapsed += previousTick === undefined ? 0 : Math.min(time - previousTick, most)
      previousTick = time
      const mix = viewChangeMix(elapsed, duration)
      setMorph(current => (current?.from === moved ? {...current, mix} : current))
      if (mix < 1) request = view.requestAnimationFrame(tick)
    }
    request = view.requestAnimationFrame(tick)
    return () => view.cancelAnimationFrame(request)
  }, [moved, duration, scrollerRef])
  return {
    frame,
    hold: held,
    overflow: moving,
    change,
    leaving: moving ? morph.from : undefined,
    mix: moving ? morph.mix : 1,
    moving: carried,
    folding,
  }
}
