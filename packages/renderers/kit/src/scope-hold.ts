// The scale held across a switch between Changes and All (`useHeldScale`): from the switch until the view has moved to
// the new scope, or until the switch is taken back before its layout lands.
import {defineMachine} from '@githubnext/projections-machine'

/** What a held scale holds: the scope switched to, the scale drawn as the switch began, and the scope laid out then. */
interface Held {
  /** The scope switched to. */
  readonly scope: string
  /** The scale drawn as the switch began. */
  readonly scale: number
  /** The scope the drawn layout was laid out for as the switch began, if the picture is laid out in the background. */
  readonly from: string | undefined
}

/**
 * Where a held scale is. `unheld`: no switch holds it. `held`: a switch holds it, its view not yet moving to the new
 * scope. `moving`: the view has started moving to the new scope, so the hold ends once nothing moves.
 */
export type ScopeHold = {readonly kind: 'unheld'} | ({readonly kind: 'held'} & Held) | ({readonly kind: 'moving'} & Held)

/**
 * What the view is doing in a render: laying out a new scope, moving to the layout it draws, and the scope that layout
 * was laid out for, in the same terms as the scope held (`ScopeHold`'s `scope`).
 */
export interface ScopeHoldView {
  switching: boolean
  moving: boolean
  laidScope?: string | undefined
}

/** What moves a held scale on, once a render. */
export type ScopeHoldEvent =
  /** The scope changed: `scale` was drawn as it did (0 before anything was), over a layout laid out for `lastLaid`. */
  | {readonly type: 'switched'; readonly scope: string; readonly scale: number; readonly lastLaid: string | undefined}
  /** What the view did in a render without a switch (`ScopeHoldView`). */
  | ({readonly type: 'viewed'} & ScopeHoldView)

/** No switch holds the scale. */
export const unheld: ScopeHold = {kind: 'unheld'}

/** A switch holds the scale drawn as it began; before anything was drawn (a scale of 0), what was held stays held. */
const hold = (state: ScopeHold, {scope, scale, lastLaid}: Extract<ScopeHoldEvent, {type: 'switched'}>): ScopeHold =>
  scale > 0 ? {kind: 'held', scope, scale, from: lastLaid} : state

/** A move to another scope's layout (the last switch's, still under way as this one began) isn't this switch's. */
const ownMove = (state: Held, view: ScopeHoldView) => view.laidScope === undefined || view.laidScope === state.scope

/**
 * Held, its view not yet moving: the view's own move marks it moving. With nothing laid out or moving, a switch taken
 * back before its layout landed (the layout drawn as it began drawn again) has nothing to move to, so it lets go.
 */
function watch(state: Extract<ScopeHold, {kind: 'held'}>, view: Extract<ScopeHoldEvent, {type: 'viewed'}>): ScopeHold {
  if (view.moving) return ownMove(state, view) ? {...state, kind: 'moving'} : state
  if (view.switching) return state
  return view.laidScope !== undefined && view.laidScope === state.from ? unheld : state
}

/** Moving: once nothing is laid out or moving, the move has run and the hold lets go. */
const settle = (state: Extract<ScopeHold, {kind: 'moving'}>, view: Extract<ScopeHoldEvent, {type: 'viewed'}>): ScopeHold =>
  view.moving || view.switching ? state : unheld

/** The lifecycle of a scale held across a scope switch (`ScopeHold`): `useHeldScale` steps it once a render. */
export const scopeHoldMachine = defineMachine<ScopeHold, ScopeHoldEvent>()({
  states: {
    unheld: {on: {switched: hold, viewed: state => state}},
    held: {on: {switched: hold, viewed: watch}},
    moving: {on: {switched: hold, viewed: settle}},
  },
})

/**
 * The hold after a render: a new one as the scope changes (`switched`, with the scale last drawn, if any was), marked
 * moving once the view moves, and let go once it has moved and nothing is laid out or moving, or once its switch is
 * taken back before its layout lands (`scopeHoldMachine`).
 */
export function nextScopeHold(
  held: ScopeHold,
  change: {switched: boolean; scope: string; drawnScale: number; lastLaid: string | undefined},
  view: ScopeHoldView,
): ScopeHold {
  const event: ScopeHoldEvent = change.switched
    ? {type: 'switched', scope: change.scope, scale: change.drawnScale, lastLaid: change.lastLaid}
    : {type: 'viewed', ...view}
  return scopeHoldMachine.transition(held, event).state
}
