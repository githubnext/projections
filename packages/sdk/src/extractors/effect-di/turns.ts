// The TypeScript helper's sources call one compiler at a time, the one last selected (selectTypeScript), so each
// analysis and each run of passes selects its project's compiler and takes its turn: two never interleave, even for
// projects on different TypeScript releases.
let queue: Promise<unknown> = Promise.resolve()

/** Run `work` once every analysis or run started before it has finished. */
export function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const turn = queue.then(work)
  // The next turn waits for this one to settle; its caller gets its result or its failure.
  queue = Promise.allSettled([turn])
  return turn
}
