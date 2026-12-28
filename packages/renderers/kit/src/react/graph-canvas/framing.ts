// The graph's frame: every layout the transition passes through, its bounds, and the stage's fit and zoom.
import {useLayoutEffect, useMemo, useRef, useState, type RefObject} from 'react'
import type {RendererFocus} from '@githubnext/projections-renderer-sdk/protocol'
import type {GraphTransition} from '../../graph-transition.js'
import type {GraphLayout} from '../../layout.js'
import {contentStart, type ContentBox, type HeldScale, type ScrollStart} from '../../zoom.js'
import {useBorderWidths} from '../border.js'
import {useFitScale} from '../fit.js'
import {useCoveredPadding, useScrolledPadding} from '../covered-padding.js'
import {useStageCover, useStageInset, useStageInsetBottom, useStageInsetTop} from '../shell/frame.js'
import {useOpeningFloor, useStageZoom} from '../zoom.js'
import type {LaidOutGraphProps} from './drawing.js'
import type {FocusArea} from '../../graph-canvas/focus.js'
import {noStrip, type StripRoom} from './graph-footer.js'
import {contentStartMargin, layoutEpsilon} from '../../constants.js'
import {graphPadding, strokeRoom, unframedBounds} from '../../constants/react.js'

/**
 * The space around a fitted graph, CSS px: `graphPadding`, or across the host's `stage-inset` (`styles/graph.css`
 * pads the drawing the same), where the drawing's sides then reach exactly to the outermost cards and routes (see
 * `useFraming`), so they line up with the host's column; and above it the host's `stage-inset-top`, where it sends
 * one, so the graph opens below what the host overlays on the frame's top. A host that says exactly what it overlays
 * (`stage-cover`) leaves the top to `useCoveredPadding`, which moves it down only where the fitted graph would reach.
 * Below it, at least the footer strip's reach (`strip`: how far the strip floating over the stage's foot reaches up
 * from the stage's bottom edge, see `GraphFooter`) and `graphPadding` above that, so the drawing keeps clear of the
 * strip as it is fitted, opened, focused and scrolled to its end. A strip that is blank until something is focused
 * shows the stage through it, so its band is balanced across the drawing (`stripPadding`).
 */
export function useGraphPadding(strip: StripRoom = noStrip): GraphPadding {
  const x = useStageInset() ?? graphPadding
  const insetTop = useStageInsetTop()
  const insetBottom = useStageInsetBottom()
  // A host that says exactly what it overlays (`stage-cover`) leaves both ends to `useCoveredPadding`; one that gives
  // only bands keeps clear of them.
  const covered = Boolean(useStageCover())
  const own = covered ? graphPadding : (insetTop ?? graphPadding)
  const band = covered ? graphPadding : Math.max(graphPadding, insetBottom ?? 0)
  const {top, y} = stripPadding(own, band, strip)
  return useMemo(() => ({x, y, top}), [x, y, top])
}

/**
 * The padding above (`top`) and below (`y`) a fitted graph, CSS px, from the space it keeps above it and below it
 * without a footer strip, and the strip (`StripRoom`): below, at least the strip's reach and `graphPadding` above it.
 * A strip that is blank until something is focused takes its height of the stage's foot all the same, so that focusing
 * never refits or moves the drawing, but the stage shows through it: half its height moves from below the drawing to
 * above it, as much as keeps the drawing clear of the strip once it shows, and what that leaves short is added above as
 * well. Unfocused, the gap above the highest card then equals the gap from the lowest card to the strip's bottom edge,
 * the stage's visible foot, as it does to the strip's top edge without one.
 */
export function stripPadding(top: number, below: number, strip: StripRoom): {top: number; y: number} {
  if (strip.reach <= 0) return {top, y: below}
  const y = Math.max(below, strip.reach + graphPadding)
  if (strip.blank <= 0) return {top, y}
  const shift = Math.max(0, Math.min(Math.floor(strip.blank / 2), y - strip.reach))
  return {top: top + strip.blank - shift, y: y - shift}
}

/** The space around a fitted graph, CSS px: across, below, and above it (`useGraphPadding`). */
export interface GraphPadding {
  x: number
  y: number
  top: number
}

/** A card's or tray's box in a layout, by its centre. */
interface FramedBox {
  x: number
  y: number
  width: number
  height: number
}

/** The boxes and route points of `layouts`, every card with its size and every tray. */
function layoutShapes(layouts: readonly GraphLayout[]): {boxes: FramedBox[]; points: {x: number; y: number}[]} {
  const boxes = layouts.flatMap(layout => [
    ...[...layout.points].flatMap(([id, point]) => {
      const size = layout.sizes.get(id)
      return size ? [{...point, ...size}] : []
    }),
    ...layout.blocks.values(),
  ])
  return {boxes, points: layouts.flatMap(layout => [...layout.routes.values()].flat())}
}

/** How far a drawing's boxes and route points reach on each side, in layout units. */
function extent(boxes: readonly FramedBox[], points: readonly {x: number; y: number}[]) {
  return {
    left: Math.min(...boxes.map(box => box.x - box.width / 2), ...points.map(point => point.x)),
    right: Math.max(...boxes.map(box => box.x + box.width / 2), ...points.map(point => point.x)),
    top: Math.min(...boxes.map(box => box.y - box.height / 2), ...points.map(point => point.y)),
    bottom: Math.max(...boxes.map(box => box.y + box.height / 2), ...points.map(point => point.y)),
  }
}

/**
 * The size of the larger of both revisions' drawings, each on its own (`GraphTransition.paired`), in layout units, or
 * undefined without them.
 */
function pairedSize(layouts: readonly GraphLayout[] | undefined): {width: number; height: number} | undefined {
  const drawn = layouts?.filter(layout => layout.points.size) ?? []
  if (!drawn.length) return undefined
  const sizes = drawn.map(layout => {
    const {boxes, points} = layoutShapes([layout])
    const reach = extent(boxes, points)
    return {width: reach.right - reach.left, height: reach.bottom - reach.top}
  })
  return {width: Math.max(...sizes.map(size => size.width)), height: Math.max(...sizes.map(size => size.height))}
}

export interface Bounds {
  minX: number
  minY: number
  width: number
  height: number
}

/**
 * Framing covers every layout the transition passes through, never the current frame, so the view never zooms while
 * scrubbing. Undefined when nothing is laid out: the canvas draws its empty state, unscaled, in placeholder bounds.
 */
export function useFraming(transition: GraphTransition, diff: boolean) {
  // With the host's stage inset the drawing reaches exactly to its outermost cards and routes across, its strokes
  // drawn past them in the inset (the drawing's overflow shows), so the cards line up with the host's column.
  const across = useStageInset() === undefined ? strokeRoom : 0
  const framing = useMemo(() => {
    if (diff) {
      const {nodes, edges, blocks} = transition.diff
      if (!nodes.length && !blocks.length && !edges.length) return undefined
      return {
        // Blocks' trays too, which reach past their cards.
        boxes: [...nodes, ...blocks].map(node => ({x: node.x, y: node.y, width: node.width, height: node.height})),
        points: edges.flatMap(edge => edge.points),
      }
    }
    const layouts = transition.layouts.filter(layout => layout.points.size)
    if (!layouts.length) return undefined
    return layoutShapes(layouts)
  }, [transition, diff])
  // A held pane is framed to the larger revision's size (`GraphTransition.paired`), its own drawing centred across and
  // at the top, so side by side's panes fit at one scale and line up at the top.
  const paired = useMemo(() => (diff ? undefined : pairedSize(transition.paired)), [transition, diff])
  const bounds = useMemo((): Bounds => {
    if (!framing) return {minX: 0, minY: 0, width: unframedBounds.width, height: unframedBounds.height}
    const own = extent(framing.boxes, framing.points)
    const width = Math.max(own.right - own.left, paired?.width ?? 0)
    const height = Math.max(own.bottom - own.top, paired?.height ?? 0)
    const left = (own.left + own.right - width) / 2 - across
    const top = own.top - strokeRoom
    return {minX: left, minY: top, width: width + 2 * across, height: height + 2 * strokeRoom}
  }, [framing, paired, across])
  return {framing, bounds, flush: across === 0}
}

/**
 * Fit (everything in view) is the least zoom and the opening view, unless it would draw text below the kit's opening
 * floor: then the view opens at the floor on the cards it draws (`drawn`) and scrolls: on their top row, centred across a
 * graph laid out top to bottom (whose layers spread out from the middle) where that row fits the view, else from its
 * leftmost card; on the top left corner of one laid out left to right, so its first layer is in view; never cutting a
 * card at its left or top edge (see `contentStart`). That is where every view opens, a diff included, unless the host
 * asks for a focus: a focus (`area`, see `focusArea`) opens on its area instead, fitted to it, at most at full size and,
 * unless `request.fit`, no smaller than the floor, where it opens on the area's reading start. `request.fit` without
 * an area fits everything whatever the floor. Zoom
 * enlarges it. All of it comes from the framing (every layout the transition passes through), so the scale only
 * changes with the frame, never while scrubbing. `hold` keeps a drawn scale across a new layout (see
 * `StageZoomOptions.hold`), held again as the fit changes while the view moves to it (`moving`). `strip` is the room the footer strip takes at the stage's foot (`StripRoom`, see
 * `useGraphPadding`). Also reads the theme's border widths.
 */
export function useGraphZoom(
  scroller: RefObject<HTMLDivElement | null>,
  framing: ReturnType<typeof useFraming>['framing'],
  bounds: Bounds,
  onAction: LaidOutGraphProps['onAction'],
  focus: {area: FocusArea | undefined; request: RendererFocus | undefined} = {area: undefined, request: undefined},
  orientation: 'vertical' | 'horizontal' = 'vertical',
  drawn: readonly ContentBox[] = [],
  hold?: HeldScale,
  strip: StripRoom = noStrip,
  moving = false,
) {
  const {area, request} = focus
  // With nothing laid out, the scroller holds only the empty state's message, which the stage doesn't scale: no floor,
  // so the view opens fitted.
  const measuredFloor = useOpeningFloor(scroller, framing)
  const floor = framing ? measuredFloor : 0
  const padding = useCoveredPadding(scroller, bounds, useGraphPadding(strip))
  const flush = useStageInset() !== undefined
  // The scale drawn last: zoomed in, a content-sized stage grows to it (see `FitOptions.drawnScale`).
  const [drawnScale, setDrawnScale] = useState(0)
  const fit = useFitScale(scroller, bounds, {
    padding,
    floor,
    drawnScale,
    ...(area && request ? {aspect: (area.box.width + 2 * padding.x) / (area.box.height + padding.top + padding.y)} : {}),
  })
  // The padding as drawn (more under a cover once the drawing scrolls), which every opening is placed in, so it never
  // changes when the person zooms or pans away from one.
  const drawnPadding = useScrolledPadding(padding, drawnScale, fit.scale, {content: bounds.height, view: fit.height})
  // Arrowheads stop on the outer edge of their target's border; a change border is inset so it never reaches further.
  const borders = useBorderWidths(scroller)
  const content = useMemo((): ContentBox => ({x: bounds.minX, y: bounds.minY, width: bounds.width, height: bounds.height}), [bounds])
  // The view opens on the start of the cards drawn when it is placed (not those that only another moment of the
  // transition draws), read when it is placed, so the start never changes, nor the view moves, while scrubbing.
  const shown = useRef(drawn)
  useLayoutEffect(() => {
    shown.current = drawn
  })
  const start = useMemo((): ScrollStart => {
    const all = (framing?.boxes ?? []).map(box => ({
      x: box.x - box.width / 2,
      y: box.y - box.height / 2,
      width: box.width,
      height: box.height,
    }))
    const align = orientation === 'vertical' ? 'centre' : 'top-left'
    // Flush with the host's stage inset, the leftmost card opens that inset from the view's edge.
    return view =>
      contentStart(
        shown.current.length ? shown.current : all,
        content,
        drawnPadding,
        contentStartMargin,
        align,
        flush ? drawnPadding.x : 0,
      )(view)
  }, [framing, content, orientation, drawnPadding, flush])
  // The bands the host's overlays take at the view's ends, and the footer strip at its foot, which a focus is fitted and
  // centred clear of.
  const covered = Boolean(useStageCover()?.length)
  const insetTop = useStageInsetTop()
  const insetBottom = useStageInsetBottom()
  const bands = useMemo(
    () => ({top: covered ? (insetTop ?? 0) : 0, bottom: Math.max(covered ? (insetBottom ?? 0) : 0, strip.reach)}),
    [covered, insetTop, insetBottom, strip.reach],
  )
  const opening = useMemo(
    () =>
      focusOpening({
        area,
        request,
        floor,
        content,
        fit: fit.scale,
        view: {width: fit.width, height: fit.height},
        padding,
        drawn: drawnPadding,
        bands,
      }),
    [area, request, floor, content, fit.scale, fit.width, fit.height, padding, drawnPadding, bands],
  )
  // While the view moves to a new layout, the scale is held again as each new fit is measured (a notice the new layout
  // brings shrinks the stage, say), so the cards keep their size through the move; after it, a resize or zoom is free.
  const [heldFit, setHeldFit] = useState(fit.scale)
  if (moving && heldFit !== fit.scale) setHeldFit(fit.scale)
  const held = useMemo(() => hold && {...hold, key: [hold.key, heldFit]}, [hold, heldFit])
  const zoom = useStageZoom(scroller, onAction, fit.scale, {floor, start, ...(opening ? {opening} : {}), ...(held ? {hold: held} : {})})
  if (drawnScale !== zoom.scale) setDrawnScale(zoom.scale)
  return {...zoom, borders, top: drawnPadding.top, bottom: drawnPadding.y}
}

/** The opening view on a focus (see `useGraphZoom`), or undefined for the default one. */
function focusOpening({
  area,
  request,
  floor,
  content,
  fit,
  view,
  padding,
  drawn,
  bands,
}: {
  area: FocusArea | undefined
  request: RendererFocus | undefined
  floor: number
  content: ContentBox
  fit: number
  view: {width: number; height: number}
  /** The space around the fitted graph (`useGraphPadding`), which the room for the focus is measured in. */
  padding: GraphPadding
  /** The padding as drawn (`useScrolledPadding`), which the opening is placed in. */
  drawn: GraphPadding
  /** The bands the host's overlays take at the view's top and bottom, CSS px (0 without a cover), the bottom at least the footer strip's. */
  bands: {top: number; bottom: number}
}): {zoom: number; start: ScrollStart; centred: boolean} | undefined {
  if (!fit) return undefined
  if (!area || !request) return request?.fit ? {zoom: 1, start: {x: 0, y: 0}, centred: false} : undefined
  const {box} = area
  // The scale at which a box fills the room the padding and the host's bands leave.
  const roomFor = (on: ContentBox) =>
    Math.min(
      Math.max(0, view.width - 2 * padding.x) / on.width,
      Math.max(0, view.height - Math.max(padding.top, bands.top) - Math.max(padding.y, bands.bottom)) / on.height,
    )
  const fitted = Math.min(1, roomFor(box))
  // The area is fitted, at most at full size and, unless the request asks to fit (`fit`), not below the floor.
  const scale = Math.max(fit, request.fit ? fitted : Math.max(fitted, floor))
  const fits = fitted >= scale * (1 - layoutEpsilon)
  const centredOn =
    (on: ContentBox): ScrollStart =>
    ({scale: viewScale, width, height}) => ({
      left: (on.x + on.width / 2 - content.x) * viewScale + drawn.x - width / 2,
      // Centred in the room the bands leave, not the whole view.
      top: (on.y + on.height / 2 - content.y) * viewScale + drawn.top - (height + bands.top - bands.bottom) / 2,
    })
  // Centred where the area fits; else centred on the item it names, with as much of what it connects to as the view
  // holds round it; else (the changes) their reading start, as the whole graph opens.
  if (fits) return {zoom: scale / fit, start: centredOn(box), centred: true}
  // The item itself (an entity's card, or a relationship's two ends) is opened whole, below the floor if it must be:
  // it is what was asked for, and cropping draws nothing the view cuts.
  if (area.item) {
    const whole = Math.max(fit, Math.min(scale, roomFor(area.item)))
    return {zoom: whole / fit, start: centredOn(area.item), centred: true}
  }
  return {zoom: scale / fit, start: contentStart(area.cards, content, drawn), centred: false}
}
