// The embedding bridge's connection: inert until the page framing the artifact says `hello`, then `ready` once a
// projection is presented, then following the selection while one is. An artifact never posts to a page that hasn't
// said `hello`, and posts only to the origin it said it from.
import {defineMachine, emit, ignore} from '@githubnext/projections-machine'

export type ConnectionState =
  /** No `hello` yet; `presenting` says whether a projection is shown, so `ready` follows a `hello` at once. */
  | {kind: 'inert'; presenting: boolean}
  /** Greeted, waiting for a projection to present. `origin` is the hello's `event.origin` (`null` for an opaque one). */
  | {kind: 'greeted'; origin: string}
  /** `ready` sent: following the selection, answering queries. */
  | {kind: 'open'; origin: string}

export type ConnectionEvent = {type: 'hello'; origin: string} | {type: 'presented'} | {type: 'withdrawn'}

/** Announces the artifact to the embedder (`ready`), at `origin`. */
export interface ConnectionEffect {
  type: 'ready'
  key: 'ready'
  origin: string
}

/** `watch` follows whether a projection is presented; `track` follows the selection and where it is drawn. */
export type ConnectionActivity = {type: 'watch'; key: 'watch'} | {type: 'track'; key: string; origin: string}

const watch: ConnectionActivity = {type: 'watch', key: 'watch'}

const open = (origin: string) => emit<ConnectionState, ConnectionEffect>({kind: 'open', origin}, {type: 'ready', key: 'ready', origin})

/** The bridge's connection, from inert to open (see `ConnectionState`). */
export const connectionMachine = defineMachine<ConnectionState, ConnectionEvent, ConnectionEffect, ConnectionActivity>()({
  states: {
    inert: {
      on: {
        hello: (state, {origin}) => (state.presenting ? open(origin) : {kind: 'greeted', origin}),
        presented: () => ({kind: 'inert', presenting: true}),
        withdrawn: () => ({kind: 'inert', presenting: false}),
      },
      activities: () => [watch],
    },
    greeted: {
      on: {
        // The embedder's origin can't change while the artifact lives: its frame goes with the page that framed it.
        hello: ignore,
        presented: state => open(state.origin),
        withdrawn: ignore,
      },
      activities: () => [watch],
    },
    open: {
      on: {
        // A second hello (an embedder that missed `ready`, or asks again) is answered again.
        hello: state => open(state.origin),
        presented: ignore,
        withdrawn: state => ({kind: 'greeted', origin: state.origin}),
      },
      activities: state => [watch, {type: 'track', key: `track:${state.origin}`, origin: state.origin}],
    },
  },
})
