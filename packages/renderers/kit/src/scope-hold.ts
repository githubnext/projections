// The scale held across a switch between Changes and All (`useHeldScale`): from the switch until the view has moved to
// the new scope, or until the switch is taken back before its layout lands.

/** A scale held across a switch: the scope switched to, the scale drawn then, and what has happened since. */
export interface ScopeHold {
  /** The scope switched to. */
  scope: string
  /** The scale drawn as the switch began. */
  scale: number
  /** Whether the view has started moving to the new scope. */
  moved: boolean
  /** The scope the drawn layout was laid out for as the switch began, if the picture is laid out in the background. */
  from: string | undefined
}

/** What the view is doing in a render: laying out a new scope, moving to it, and the scope of the layout it draws. */
export interface ScopeHoldView {
  switching: boolean
  moving: boolean
  laidScope?: string | undefined
}

/**
 * The hold after a render: a new one as the scope changes (`switched`, with the scale last drawn, if any was), marked
 * once the view moves, and let go once it has moved and nothing is laid out or moving. A switch taken back before its
 * layout lands (the layout drawn as it began is drawn again, and nothing is laid out or moving) has nothing to move
 * to: its hold is let go too, so a later fit or zoom isn't held to it.
 */
export function nextScopeHold(
  held: ScopeHold | undefined,
  change: {switched: boolean; scope: string; drawnScale: number; lastLaid: string | undefined},
  view: ScopeHoldView,
): ScopeHold | undefined {
  if (change.switched) {
    return change.drawnScale > 0 ? {scope: change.scope, scale: change.drawnScale, moved: false, from: change.lastLaid} : held
  }
  if (!held) return held
  if (view.moving) return held.moved ? held : {...held, moved: true}
  if (view.switching) return held
  if (held.moved) return undefined
  const undone = view.laidScope !== undefined && view.laidScope === held.from
  return undone ? undefined : held
}
