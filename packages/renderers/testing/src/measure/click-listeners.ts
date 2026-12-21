// Which elements listen for clicks themselves, so a check can find a control by what it does, not only by its markup.

/** A click listener as the browser keeps it: the callback and its capture flag, which together identify it. */
interface Registration {
  listener: EventListenerOrEventListenerObject
  capture: boolean
}

/** The click listeners the renderer document has on each element (`watchClickListeners`). */
const listeners = new WeakMap<EventTarget, Registration[]>()
let watching = false

/** Whether a listener's event type is a click. */
const isClick = (type: string) => type === 'click'

/** A registration's capture flag, from `addEventListener`'s or `removeEventListener`'s options. */
const captureOf = (options: EventListenerOptions | boolean | undefined) =>
  typeof options === 'boolean' ? options : options?.capture === true

/** The index of the registration of `listener` with `capture` on `target`, or -1. */
function registered(target: EventTarget, listener: EventListenerOrEventListenerObject, capture: boolean): number {
  return (listeners.get(target) ?? []).findIndex(entry => entry.listener === listener && entry.capture === capture)
}

/** Forgets the registration of `listener` with `capture` on `target`, as the browser does when it goes. */
function forget(target: EventTarget, listener: EventListenerOrEventListenerObject, capture: boolean): void {
  const index = registered(target, listener, capture)
  if (index !== -1) listeners.get(target)?.splice(index, 1)
}

/**
 * Records every click listener the renderer document adds to an element from now on (`addEventListener`), as the
 * browser keeps them: once per callback and capture flag, forgotten when removed with the same flag, when a `once`
 * listener has fired, or when its `signal` aborts (and never kept when that signal had already). The check probe calls
 * it as it is injected, before the renderer's own scripts run.
 */
export function watchClickListeners(): void {
  if (watching) return
  watching = true
  const add: unknown = Object.getOwnPropertyDescriptor(EventTarget.prototype, 'addEventListener')?.value
  const remove: unknown = Object.getOwnPropertyDescriptor(EventTarget.prototype, 'removeEventListener')?.value
  if (typeof add !== 'function' || typeof remove !== 'function') return
  EventTarget.prototype.addEventListener = function (
    this: EventTarget,
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: AddEventListenerOptions | boolean,
  ) {
    Reflect.apply(add, this, [type, listener, options])
    const capture = captureOf(options)
    const signal = typeof options === 'object' ? options.signal : undefined
    if (!listener || !isClick(type) || signal?.aborted === true || registered(this, listener, capture) !== -1) return
    listeners.set(this, [...(listeners.get(this) ?? []), {listener, capture}])
    const gone = () => {
      forget(this, listener, capture)
    }
    // Added after the renderer's listener, in the same phase, so it runs once that one has.
    if (typeof options === 'object' && options.once === true) Reflect.apply(add, this, [type, gone, {capture, once: true}])
    if (signal) Reflect.apply(add, signal, ['abort', gone, {once: true}])
  }
  EventTarget.prototype.removeEventListener = function (
    this: EventTarget,
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean,
  ) {
    if (listener && isClick(type)) forget(this, listener, captureOf(options))
    Reflect.apply(remove, this, [type, listener, options])
  }
}

/** The element's own property whose name starts with `prefix`, as React names its with a random suffix. */
function keyed(element: Element, prefix: string): string | undefined {
  return Object.keys(element).find(name => name.startsWith(prefix))
}

/** The handler React keeps in its props on the element it rendered (`__reactProps$…`) and calls from its root. */
function reactHandler(element: Element, name: 'onClick' | 'onClickCapture'): unknown {
  const key = keyed(element, '__reactProps$')
  const props: unknown = key === undefined ? undefined : Reflect.get(element, key)
  if (typeof props !== 'object' || props === null) return undefined
  return Reflect.get(props, name)
}

/**
 * Whether the element itself handles a click: a listener added to it (`watchClickListeners`), an `onclick` handler, a
 * React `onClick` (React listens at its root and calls the element's own handler), or Solid's or Svelte's delegated
 * `$$click` and `__click`. What React adds to the root it renders into (marked `_reactListening…`), its listeners and
 * an empty `onclick`, is its delegation, not a handler of the root's own.
 */
export function listensForClicks(element: HTMLElement | SVGElement): boolean {
  const reactRoot = keyed(element, '_reactListening') !== undefined
  if (!reactRoot && ((listeners.get(element)?.length ?? 0) > 0 || typeof element.onclick === 'function')) return true
  if (typeof reactHandler(element, 'onClick') === 'function' || typeof reactHandler(element, 'onClickCapture') === 'function') return true
  return ['$$click', '__click'].some(key => typeof Reflect.get(element, key) === 'function')
}
