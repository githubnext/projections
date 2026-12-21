// The lifecycle of a picture laid out for each scope in the background (`useLaidOutScope`): it rests on the layout of the
// scope it was laid out for, and when the host asks for another scope it lays that out while the old layout stays drawn,
// until a layout for the scope last asked for arrives, however often the person switches back and forth meanwhile.
import {defineMachine, ignore} from '@githubnext/projections-machine'

/**
 * Where a scope switch is. `resting`: the picture drawn is laid out for `scope`. `laying`: it is still the one laid out
 * for `from`, while the scope last asked for, `to`, is laid out (`to` may be `from` again, when the person switched
 * back before the new layout arrived).
 */
export type ScopeLayout =
  | {readonly kind: 'resting'; readonly scope: string}
  | {readonly kind: 'laying'; readonly from: string; readonly to: string}

/** What moves a scope switch on. */
export type ScopeLayoutEvent =
  /** The host asked for `scope`. */
  | {readonly type: 'asked'; readonly scope: string}
  /** A layout for `scope` arrived. */
  | {readonly type: 'laid'; readonly scope: string}

/** A switch resting on the layout of `scope`. */
export const scopeLayoutStart = (scope: string): ScopeLayout => ({kind: 'resting', scope})

/** Asked for another scope, the picture rests on its layout until the new one arrives; asked for its own, nothing changes. */
function ask(state: Extract<ScopeLayout, {kind: 'resting'}>, event: Extract<ScopeLayoutEvent, {type: 'asked'}>): ScopeLayout {
  if (event.scope === state.scope) return state
  return {kind: 'laying', from: state.scope, to: event.scope}
}

/** Asked for a scope again while laying one out, it waits for that one instead. */
function reask(state: Extract<ScopeLayout, {kind: 'laying'}>, event: Extract<ScopeLayoutEvent, {type: 'asked'}>): ScopeLayout {
  if (event.scope === state.to) return state
  return {...state, to: event.scope}
}

/** The layout waited for lands it; a layout for a scope no longer asked for changes nothing. */
function land(state: Extract<ScopeLayout, {kind: 'laying'}>, event: Extract<ScopeLayoutEvent, {type: 'laid'}>): ScopeLayout {
  if (event.scope !== state.to) return state
  return scopeLayoutStart(event.scope)
}

/** The lifecycle of a scope switch of a picture laid out in the background (`ScopeLayout`): `useLaidOutScope` runs it. */
export const scopeLayoutMachine = defineMachine<ScopeLayout, ScopeLayoutEvent>()({
  states: {
    resting: {on: {asked: ask, laid: ignore}},
    laying: {on: {asked: reask, laid: land}},
  },
})
