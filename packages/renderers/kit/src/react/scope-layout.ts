// A picture laid out for each scope in the background, across a switch between Changes and All: the old scope's layout
// stays drawn until the new one's arrives, then the view moves from one to the other (`useViewMorph`).
import {useLayoutEffect, useState} from 'react'
import {useMachine} from '@githubnext/projections-machine/react'
import {scopeLayoutMachine, scopeLayoutStart} from './scope-layout-lifecycle.js'

/** A layout to draw across a scope switch (`useLaidOutScope`). */
export interface LaidOutScope<L> {
  /** What to draw: the layout laid out for the scope asked for, or while it is laid out, the one drawn before. */
  layout: L | undefined
  /** The scope `layout` was laid out for: key `useViewMorph` on it, so the view moves once the new layout arrives. */
  laidScope: string
  /** Whether a new scope is being laid out while the old one's layout is drawn: draw it busy. */
  switching: boolean
}

/**
 * The layout to draw of a picture laid out for each scope in the background: `laidOut`, the layout for the scope asked
 * for (`scope`, as `useScopeMorph` keys it), undefined while it is laid out. Across a switch, the layout drawn before
 * stays drawn (`switching`) until one for the scope last asked for arrives, however often the person switches back and
 * forth meanwhile (`scopeLayoutMachine`); `laidScope` changes in the render that first draws the new layout. A layout
 * laid out again for the same scope (another size, another side) is drawn as it arrives.
 */
export function useLaidOutScope<L>(scope: string, laidOut: L | undefined): LaidOutScope<L> {
  const [state, send] = useMachine(scopeLayoutMachine, {state: scopeLayoutStart(scope)})
  const [held, setHeld] = useState(laidOut)
  useLayoutEffect(() => send({type: 'asked', scope}), [scope, send])
  useLayoutEffect(() => {
    if (laidOut !== undefined) send({type: 'laid', scope})
  }, [laidOut, scope, send])
  // Derived in the render that draws it, once the machine has heard the scope asked for (resting on it, or laying it
  // out): the view changes with the layout it draws. A layout already to hand as another scope is asked for lands in
  // the render after, the old one drawn until then, so what the switch began from is what it moves from.
  const landed = laidOut !== undefined && (state.kind === 'resting' ? state.scope === scope : state.to === scope)
  // Only a landed layout is the one to keep drawing through the next switch.
  if (landed && held !== laidOut) setHeld(laidOut)
  if (landed) return {layout: laidOut, laidScope: scope, switching: false}
  if (state.kind === 'laying') return {layout: held, laidScope: state.from, switching: true}
  // Asked for another scope in this very render, before the machine hears of it: the old layout stays drawn from now.
  if (scope !== state.scope) return {layout: held, laidScope: state.scope, switching: true}
  return {layout: laidOut, laidScope: state.scope, switching: false}
}
