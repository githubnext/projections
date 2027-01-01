// The view of a picture laid out for each scope (`useLaidOutScope`) across a switch between Changes and All: the stage keeps
// the scale it drew (`useHeldScale`), and a card the person was looking at stays where it was on screen while the rest
// move to the new layout around it (`useKeptView`).
import {use, useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject} from 'react'
import {ScopeSwitchContext} from './shell/scope-glide.js'
import {usePainted} from './painted.js'
import type {ViewMorphing} from './view-morph.js'
import type {HeldScale} from '../zoom.js'
import {useMachine} from '@githubnext/projections-machine/react'
import {cameraLeastMovePx} from '../constants/scope-camera.js'
import {cameraHoldMachine, freeCamera} from '../camera-hold.js'
import {nextScopeHold, unheld, type ScopeHold, type ScopeHoldView} from '../scope-hold.js'

/**
 * The drawn scale to hold across a switch between Changes and All (`StageZoomOptions.hold`): the scale drawn as `scope`
 * changed (`drawnScale`, the last render's), held again as each new fit is measured while the new layout is laid out
 * (`switching`) and the view moves to it (`moving`), and let go once the move has run, or once the switch is taken
 * back before its layout lands (`laidScope`, for a picture laid out in the background: see `nextScopeHold`). Without a
 * switch, undefined, so the view opens as it always has. Under reduced motion, where nothing moves, it is held until
 * the next switch.
 */
export function useHeldScale(scope: string, drawnScale: number, fit: number, view: ScopeHoldView): HeldScale | undefined {
  const [held, setHeld] = useState<ScopeHold>(unheld)
  const [seen, setSeen] = useState(scope)
  // The scope of the layout the last render drew, for a picture laid out in the background (`laidScope`).
  const [lastLaid, setLastLaid] = useState(view.laidScope)
  // A scope that arrives before the page is first painted is no switch anyone saw: the view opens on it as ever.
  const painted = usePainted()
  const next = nextScopeHold(held, {switched: seen !== scope && painted.current, scope, drawnScale, lastLaid}, view)
  if (seen !== scope) setSeen(scope)
  if (lastLaid !== view.laidScope) setLastLaid(view.laidScope)
  if (next !== held) setHeld(next)
  if (held.kind === 'unheld') return undefined
  return {key: `${held.scope} ${view.switching ? 'laying out' : 'laid out'} ${fit}`, scale: held.scale, below: true}
}

/** Each card's box on screen, by the ID its `attribute` names. */
function cardBoxes(canvas: Element, attribute: string): Map<string, DOMRect> {
  const boxes = new Map<string, DOMRect>()
  for (const node of canvas.querySelectorAll(`[${attribute}]`)) {
    const id = node.getAttribute(attribute)
    if (id !== null && getComputedStyle(node).visibility !== 'hidden') boxes.set(id, node.getBoundingClientRect())
  }
  return boxes
}

/** How much of a box shows in the view, CSS px². */
const shownArea = (box: DOMRect, view: DOMRect) =>
  Math.max(0, Math.min(box.right, view.right) - Math.max(box.left, view.left)) *
  Math.max(0, Math.min(box.bottom, view.bottom) - Math.max(box.top, view.top))

/**
 * How far `element`, and what it sits in up to `stage`, are drawn from where they are laid out by translations of their
 * own (a transform's, or the `translate` property's, such as the offset `keptViewStyle` draws), CSS px on screen: each
 * translation is in its parent's units, so it is drawn as far as the scales of what holds it (a zoomed drawing's) make it.
 */
function translatedBy(element: Element, stage: Element): {x: number; y: number} {
  // Each element's own translation and scale, from `element` up to the stage.
  const chain: {x: number; y: number; scaleX: number; scaleY: number}[] = []
  for (let at: Element | null = element; at && at !== stage; at = at.parentElement) {
    const style = getComputedStyle(at)
    const matrix = style.transform === 'none' ? new DOMMatrixReadOnly() : new DOMMatrixReadOnly(style.transform)
    const [across = '0', down = '0'] = style.translate === 'none' ? [] : style.translate.split(' ')
    chain.push({
      x: matrix.e + Number.parseFloat(across),
      y: matrix.f + Number.parseFloat(down),
      scaleX: Math.hypot(matrix.a, matrix.b),
      scaleY: Math.hypot(matrix.c, matrix.d),
    })
  }
  let x = 0
  let y = 0
  let scaleX = 1
  let scaleY = 1
  // From the stage down: each translation drawn at the scale of everything above it.
  for (const step of chain.toReversed()) {
    x += step.x * scaleX
    y += step.y * scaleY
    scaleX *= step.scaleX
    scaleY *= step.scaleY
  }
  return {x, y}
}

/**
 * Where `drawing` is laid out in `stage`'s content, CSS px: unmoved by scrolling, which is the person's or the host's to
 * do, and by translations drawn on it or what holds it (the offset `keptViewStyle` draws). Read from where it is drawn
 * against the stage, not from offsets, whose origin is whichever ancestor is positioned or transformed: the offset
 * itself would move it.
 */
function placedIn(drawing: Element, stage: HTMLElement): {x: number; y: number} {
  const box = drawing.getBoundingClientRect()
  const frame = stage.getBoundingClientRect()
  const shift = translatedBy(drawing, stage)
  return {
    x: box.left - frame.left - stage.clientLeft + stage.scrollLeft - shift.x,
    y: box.top - frame.top - stage.clientTop + stage.scrollTop - shift.y,
  }
}

/** The drawing as the switch began: each card's box and the canvas's, on screen. */
interface Seen {
  cards: Map<string, DOMRect>
  canvas: DOMRect
}

/** How far the drawing is offset from where the stage lays it out, CSS px, as a scope switch lands. */
export interface CameraOffset {
  /** Across, CSS px. */
  x: number
  /** Down, CSS px. */
  y: number
}

/** What `useKeptView` reads of the switch and the picture. */
export interface KeptViewOptions {
  /** Whether a new scope is laid out while the old one's layout is drawn (`LaidOutScope.switching`). */
  switching: boolean
  /** The scope the drawn layout was laid out for (`LaidOutScope.laidScope`). */
  laidScope: string
  /** Whether the cards' own move is under way (`ViewMorphing.moving`), as of the last render. */
  morphing: boolean
  /** The host's reduced motion: the view is only scrolled. */
  reducedMotion: boolean
  /** The attribute each card carries, naming the same card in both layouts (such as `data-entity-id`). */
  cards: string
}

/**
 * Keeps a card the person was looking at where it was on screen across a scope switch, as the graph canvas does, while
 * the rest move around it. As the host's new scope arrives (the kit shell's `ScopeSwitchContext`), or else as the
 * switch begins (`switching`), it notes where every card and the canvas are; once the
 * new scope's layout is drawn (`laidScope` changes), it scrolls so the card both layouts draw that showed most of
 * itself in the view has its centre where the new layout puts it under where its centre was. The cards start their move where the old layout
 * put them (`morphLayout`), so the drawing is drawn `offset` away from where the stage lays it out, by how far the
 * scroll moved the canvas: draw it at `offset` times `1 - mix` of the cards' own move (`ViewMorphing.mix`), so the kept
 * card stays put on the cards' own clock, and add the offset to how far they travel (`travel`), which times the move.
 * While the drawing is offset (until the cards' move has run, or `cameraHoldMs` if it hasn't started by then:
 * `cameraHoldMachine`), later commits whose fit or padding move it in the stage are scrolled back. Under reduced motion it only scrolls. `keep` tells the stage the view was placed.
 */
export function useKeptView(
  scroller: RefObject<HTMLElement | null>,
  canvas: RefObject<Element | null>,
  view: KeptViewOptions,
  keep: () => void,
): {offset: CameraOffset | undefined; travel: () => number} {
  const {switching, laidScope, morphing, reducedMotion, cards} = view
  const before = useRef<Seen>(undefined)
  const painted = usePainted()
  const landed = useRef(laidScope)
  const [offset, setOffset] = useState<CameraOffset>()
  // The scope the offset was set for: in the render a new one lands, the drawing is drawn without one, so what the
  // landing measures is the new layout at rest, not the last switch's move.
  const [offsetScope, setOffsetScope] = useState(laidScope)
  const travelled = useRef(0)
  // Until the cards' move ends: where the drawing is laid out in the stage (`cameraHoldMachine`).
  const [, sendHold, holdActor] = useMachine(cameraHoldMachine, {
    state: freeCamera,
    effects: {
      scroll: ({x, y}) => {
        scroller.current?.scrollBy({left: x, top: y, behavior: 'instant'})
        keep()
      },
      // The drawing is drawn without its offset again: the stage notes the view as it is now. Noted while the offset was
      // drawn (a transform, which the scroll range counts), its next placement would centre the view where it was then.
      release: () => {
        travelled.current = 0
        keep()
      },
    },
  })
  // Where everything was as the host's new scope arrived, before anything of it is drawn (the shell's announcement), or
  // else as the old layout is drawn while the new one is laid out.
  const subscribeSwitch = use(ScopeSwitchContext)
  useEffect(
    () =>
      subscribeSwitch?.(() => {
        if (canvas.current) before.current = {cards: cardBoxes(canvas.current, cards), canvas: canvas.current.getBoundingClientRect()}
      }),
    [subscribeSwitch, canvas, cards],
  )
  useLayoutEffect(() => {
    if (switching && painted.current && canvas.current && !before.current) {
      before.current = {cards: cardBoxes(canvas.current, cards), canvas: canvas.current.getBoundingClientRect()}
    }
    // A switch taken back before it landed (`useLaidOutScope`) lands nowhere: what it noted is the next one's to note.
    if (!switching && landed.current === laidScope) before.current = undefined
  }, [switching, laidScope, canvas, cards, painted])
  // While the new scope is laid out, what is drawn may still be moving (the last switch's move steps on, switched back
  // mid-move): what is noted follows each frame drawn, so the landing starts from the frame the return move starts from.
  useLayoutEffect(() => {
    if (switching && before.current && canvas.current) {
      before.current = {cards: cardBoxes(canvas.current, cards), canvas: canvas.current.getBoundingClientRect()}
    }
  })
  // While the old layout is drawn as the new one is laid out, the person may pan: what is noted follows, so the landing
  // keeps the card where they moved it rather than where it was as the switch began.
  useEffect(() => {
    const element = scroller.current
    if (!switching || !element) return undefined
    const follow = () => {
      if (before.current && canvas.current) {
        before.current = {cards: cardBoxes(canvas.current, cards), canvas: canvas.current.getBoundingClientRect()}
      }
    }
    element.addEventListener('scroll', follow, {passive: true})
    return () => element.removeEventListener('scroll', follow)
  }, [switching, scroller, canvas, cards])
  // Each commit while the view is held: where it drew the drawing in the stage, and whether the cards still move. Its
  // offset is drawn only while the cards move, so it needn't be cleared here: the next landing replaces it.
  useLayoutEffect(() => {
    const element = scroller.current
    const drawing = canvas.current
    if (holdActor.getState().kind === 'free' || !element || !drawing) return
    sendHold({type: 'drawn', at: placedIn(drawing, element), morphing})
  })
  useLayoutEffect(() => {
    if (landed.current === laidScope) return
    landed.current = laidScope
    const was = before.current
    before.current = undefined
    setOffset(undefined)
    travelled.current = 0
    const element = scroller.current
    const drawing = canvas.current
    if (!was || !element || !drawing) return
    // Drawn now at rest in the new layout: the cards' own move starts in a later effect.
    const now = cardBoxes(drawing, cards)
    const viewport = element.getBoundingClientRect()
    // The card both layouts draw that shows most of itself in the view: the one the person was most likely reading.
    const kept = [...was.cards]
      .filter(([id, box]) => now.has(id) && shownArea(box, viewport) > 0)
      .toSorted(([, a], [, b]) => shownArea(b, viewport) - shownArea(a, viewport))[0]
    const box = kept && now.get(kept[0])
    // Centre on centre: the cards' move carries each card's centre (`morphLayout`), so a card that grows or shrinks
    // between the layouts stays put through it.
    if (kept && box) {
      element.scrollBy({
        left: box.left + box.width / 2 - (kept[1].left + kept[1].width / 2),
        top: box.top + box.height / 2 - (kept[1].top + kept[1].height / 2),
        behavior: 'instant',
      })
    }
    keep()
    if (reducedMotion) return
    const after = drawing.getBoundingClientRect()
    const shift = {x: was.canvas.left - after.left, y: was.canvas.top - after.top}
    sendHold({type: 'landed', landing: performance.now(), ...placedIn(drawing, element)})
    if (Math.max(Math.abs(shift.x), Math.abs(shift.y)) < cameraLeastMovePx) return
    travelled.current = Math.hypot(shift.x, shift.y)
    setOffset(shift)
    setOffsetScope(laidScope)
  }, [laidScope, scroller, canvas, keep, reducedMotion, cards, sendHold])
  const travel = useCallback(() => travelled.current, [])
  return {offset: offsetScope === laidScope ? offset : undefined, travel}
}

/**
 * The style that draws the picture at `offset` from where the stage lays it out (`useKeptView`), `1 - mix` of the way
 * through the cards' own move (`useViewMorph`), so the kept card stays put on the cards' clock: spread it onto the
 * element the drawing is laid out in.
 */
export function keptViewStyle(offset: CameraOffset | undefined, morph: Pick<ViewMorphing<unknown>, 'moving' | 'mix'>): CSSProperties {
  if (!offset || !morph.moving) return {}
  const rest = 1 - morph.mix
  return {transform: `translate(${offset.x * rest}px, ${offset.y * rest}px)`}
}
