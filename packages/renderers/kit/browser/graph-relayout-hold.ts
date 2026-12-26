// For graph-relayout.spec.ts: lets the spec hold back the graph layout worker's answers, so a layout lands as late as a
// busy machine's does (its worker starved of CPU while the renderer's frames go on).
const held: (() => void)[] = []
let holding = false

class HeldWorker extends Worker {
  override addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void {
    if (type !== 'message' || typeof listener !== 'function') {
      super.addEventListener(type, listener, options)
      return
    }
    super.addEventListener(
      type,
      event => {
        if (holding) held.push(() => listener.call(this, event))
        else listener.call(this, event)
      },
      options,
    )
  }
}

/**
 * Holds what every layout worker started from now on answers from a `pk-test-hold` event until a `pk-test-release`
 * one. Call it before the kit lays anything out: it starts its worker with its first layout.
 */
export function holdLayoutsOnRequest() {
  addEventListener('pk-test-hold', () => {
    holding = true
  })
  addEventListener('pk-test-release', () => {
    holding = false
    for (const answer of held.splice(0)) answer()
  })
  globalThis.Worker = HeldWorker
}
