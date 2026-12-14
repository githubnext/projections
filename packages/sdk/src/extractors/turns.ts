// The TypeScript helper's sources call one compiler at a time, the one last selected (selectTypeScript), and nestjs-di
// loads an application into the process (its module hooks and working directory), so each analysis, and each run of
// effect-di's passes, takes its turn, whichever library starts it: two never interleave, even for projects on
// different TypeScript releases.
let queue: Promise<unknown> = Promise.resolve()

/** Run `work` once every analysis or run started before it has finished. */
export function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const turn = queue.then(work)
  // The next turn waits for this one to settle; its caller gets its result or its failure.
  queue = Promise.allSettled([turn])
  return turn
}
