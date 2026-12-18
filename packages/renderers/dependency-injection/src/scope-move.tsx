import {useMemo, useRef, useState, type CSSProperties, type ReactNode, type RefObject} from 'react'
import {keptViewStyle, useHeldScale, useKeptView, useViewMorph, type RendererProps} from '@githubnext/projections-renderer-kit/react'
import type {accepts} from './accepts.js'
import {morphPicture, pictureTravel, sampleRoute, stageHold, type DiPicture, type HeldScale} from './scope-morph.js'
import type {DiDiff, DiDiffUnit} from './diff-model.js'
import {diMetrics} from './geometry.js'
import {growingClipMargin} from './constants.js'

type Props = RendererProps<typeof accepts>

/** Which scope a diff is drawn in, Changes or All, and whether its cards are moving from the other's layout. */
export interface ScopeHold {
  scope: string
  /** The scale the stage holds (`StageZoomOptions.hold`): while the cards move, else the view's own, if any. */
  hold: HeldScale | undefined
  morphing: boolean
  setMorphing: (morphing: boolean) => void
}

/**
 * The scale the stage holds: a switch between Changes and All's while it holds (the kit's `useHeldScale`), unless the
 * person opened or folded a module since it began (`earlier`, the view's own), which the stage then keeps (`stageHold`).
 */
export function useScopeHold(scope: Props['scope'], drawnScale: number, fit: number, earlier?: HeldScale): ScopeHold {
  const key = scope ? 'changes' : 'all'
  const [morphing, setMorphing] = useState(false)
  const held = useHeldScale(key, drawnScale, fit, {switching: false, moving: morphing})
  // The view's own hold as the switch to this scope began: the one a switch retires.
  const [switched, setSwitched] = useState<{scope: string; superseded: unknown}>({scope: key, superseded: undefined})
  const superseded = switched.scope === key ? switched.superseded : earlier?.key
  if (switched.scope !== key) setSwitched({scope: key, superseded})
  return {scope: key, hold: stageHold(held, earlier, superseded), morphing, setMorphing}
}

/** What `useScopeMove` needs from the view: its stage, its new layout and how it is drawn. */
export interface ScopeMoveView {
  scroller: RefObject<HTMLElement | null>
  /** The stage's `keep`, telling it the view was placed. */
  keep: () => void
  scale: number
  target: DiPicture
  diff: DiDiff
  reducedMotion: Props['reducedMotion']
  /** The document the layout comes from: a switch moves the cards only within one. */
  document: unknown
}

/**
 * The picture to draw as a switch between Changes and All moves the cards, frames and arrows from one layout to the
 * other (`morphPicture`), the card in view kept where it was (the kit's `useKeptView`), with the canvas's ref and style
 * (while it moves, the canvas draws past its bounds) and how tall each card will be.
 */
export function useScopeMove(
  hold: ScopeHold,
  view: ScopeMoveView,
): {picture: DiPicture; canvas: RefObject<SVGSVGElement | null>; style: CSSProperties; heights: ReadonlyMap<string, number>} {
  const {scroller, keep, scale, target, diff, reducedMotion, document} = view
  const canvas = useRef<SVGSVGElement>(null)
  const camera = useKeptView(
    scroller,
    canvas,
    {switching: false, laidScope: hold.scope, morphing: hold.morphing, reducedMotion, cards: 'data-unit-id'},
    keep,
  )
  const ends = useMemo(() => new Map(diff.links.map(link => [link.key, {from: link.fromId, to: link.toId}])), [diff])
  const morph = useViewMorph(target, hold.scope, (from, to, mix) => morphPicture(from, to, mix, ends, sampleRoute), {
    reducedMotion,
    // As far as the farthest card travels, or the drawing itself does, whichever is farther.
    travel: (from, to) => Math.max(pictureTravel(from, to) * scale, camera.travel()),
    document,
  })
  if (hold.morphing !== morph.moving) hold.setMorphing(morph.moving)
  const style = keptViewStyle(camera.offset, morph)
  // The picture is drawn in the new layout's bounds, so while it moves a card on its way from a wider or taller layout
  // is drawn past them: shown there rather than clipped, until it arrives.
  // How tall each card will be, so one a switch grows shows what it holds only as room opens (`Growing`).
  const heights = useMemo(() => new Map(target.units.map(unit => [unit.id, unit.height])), [target])
  return {picture: morph.frame, canvas, style: morph.moving ? {...style, overflow: 'visible'} : style, heights}
}

/**
 * What only the new layout draws, faded in as a scope switch moves to it (`DiPicture.arriving`); the rest as it is. Its
 * group stays as the move ends, so what it holds (a card reached by the keyboard) stays where it is in the tree.
 */
export function Arriving({presence, children}: {presence: number | undefined; children: ReactNode}) {
  return <g opacity={presence}>{children}</g>
}

/**
 * `links` drawn by `draw`, those a scope switch brings in (`arriving`, by key) drawn again by it in a layer of their own,
 * as present as they are, so an arriving arrow's raised shaft and origin fade in with it.
 */
export function ArrivingLinks<Link extends {key: string}>({
  links,
  arriving,
  draw,
}: {
  links: readonly Link[]
  arriving: ReadonlyMap<string, number>
  draw: (links: readonly Link[]) => ReactNode
}) {
  const coming = links.filter(link => arriving.has(link.key))
  const presence = coming.length ? Math.min(...coming.map(link => arriving.get(link.key) ?? 1)) : undefined
  // Both layers always, so neither is drawn anew as a move starts or ends.
  return (
    <>
      {draw(links.filter(link => !arriving.has(link.key)))}
      <g opacity={presence}>{draw(coming)}</g>
    </>
  )
}

/**
 * A card as a scope switch moves it: fading in if only the new layout draws it (`presence`, as `Arriving`), and, drawn
 * shorter than it will be (`height`), as the switch grows it: what it holds (a listing's new rows) is
 * shown only as room opens, inside the card as drawn, never past its foot. At its full height, as it is.
 */
export function Growing({
  unit,
  height,
  presence,
  id,
  children,
}: {
  unit: DiDiffUnit
  height: number | undefined
  /** How present the card is while a switch fades it in (`Arriving`). */
  presence: number | undefined
  id: string
  children: ReactNode
}) {
  const grows = height !== undefined && unit.height < height
  const top = unit.y - diMetrics.height / 2
  return (
    <g opacity={presence} clipPath={grows ? `url(#${id})` : undefined}>
      {grows && (
        <clipPath id={id}>
          <rect
            x={unit.x - unit.width / 2 - growingClipMargin}
            y={top - growingClipMargin}
            width={unit.width + 2 * growingClipMargin}
            height={unit.height + 2 * growingClipMargin}
          />
        </clipPath>
      )}
      {children}
    </g>
  )
}
