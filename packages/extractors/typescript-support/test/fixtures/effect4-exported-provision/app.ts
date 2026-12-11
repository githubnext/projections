import {Context, Effect, Layer} from 'effect'

const Bridge = Context.Service<{status: string}>('fixture/Bridge')
const bridge = Layer.effect(Bridge, Effect.acquireRelease(Effect.succeed({status: 'ready'}), () => Effect.void))
const read = Effect.gen(function* () {
  return (yield* Bridge).status
})

export const deferred = read.pipe(Effect.provide(bridge))
export const startup = Effect.runPromise(Effect.provide(read, bridge))

// Exported by name rather than as declared: still a value a caller runs.
const named = read.pipe(Effect.provide(bridge))
export {named as renamed}

// Never exported, so its provision runs once, with the module.
const internal = read.pipe(Effect.provide(bridge))
void internal

// `local` typed as `true`, however it is written.
export const isolated = Effect.runPromise(Effect.provide(read, bridge, {local: true as const}))
