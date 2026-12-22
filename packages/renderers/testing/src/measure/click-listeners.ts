// Which elements listen for clicks themselves, so a check can find a control by what it does, not only by its markup.

/**
 * A click listener as the browser keeps it: the callback and its capture flag, which together identify it; what was
 * handed to the browser for it (`native`, a wrapper for a `once` listener); and what forgets it when the browser does.
 */
interface Registration {
  listener: EventListenerOrEventListenerObject
  capture: boolean
  native: EventListenerOrEventListenerObject
  cleanup: AbortController
}

/** The click listeners the renderer document has on each element (`watchClickListeners`). */
const listeners = new WeakMap<EventTarget, Registration[]>()
let watching = false

/** Whether a listener's event type is a click. */
const isClick = (type: string) => type === 'click'

/** Listener options as an object, if they are one: a boolean is only the capture flag, and `null` is none. */
const optionsObject = <T extends EventListenerOptions>(options: T | boolean | null | undefined): T | undefined =>
  typeof options === 'object' && options !== null ? options : undefined

/** A registration's capture flag, from `addEventListener`'s or `removeEventListener`'s options. */
const captureOf = (options: EventListenerOptions | boolean | null | undefined) =>
  typeof options === 'boolean' ? options : optionsObject(options)?.capture === true

/** The registration of `listener` with `capture` on `target`, if the browser keeps one. */
function registered(target: EventTarget, listener: EventListenerOrEventListenerObject, capture: boolean): Registration | undefined {
  return listeners.get(target)?.find(entry => entry.listener === listener && entry.capture === capture)
}

/** Forgets one registration, as the browser does when it goes, and stops what was watching for that. */
function forget(target: EventTarget, registration: Registration): void {
  const kept = listeners.get(target)
  const index = kept?.indexOf(registration) ?? -1
  if (index !== -1) kept?.splice(index, 1)
  registration.cleanup.abort()
}

/** Calls a listener as the browser would: a function with the target as `this`, or an object's `handleEvent`. */
function call(listener: EventListenerOrEventListenerObject, target: EventTarget, event: Event): void {
  if (typeof listener === 'function') Reflect.apply(listener, target, [event])
  else listener.handleEvent(event)
}

/**
 * Records every click listener the renderer document adds to an element from now on (`addEventListener`), as the
 * browser keeps them: once per callback and capture flag, forgotten when removed with the same flag, when a `once`
 * listener is called (it is handed to the browser wrapped, so it is forgotten as it runs; removing it removes the
 * wrapper), or when its `signal` aborts, and never kept when that signal had already. The check probe calls it as it
 * is injected, before the renderer's own scripts run.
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
    options?: AddEventListenerOptions | boolean | null,
  ) {
    const given = optionsObject(options)
    const capture = captureOf(options)
    if (!listener || !isClick(type) || given?.signal?.aborted === true) {
      Reflect.apply(add, this, [type, listener, options])
      return
    }
    // The browser ignores a listener it already has; so does the record.
    if (registered(this, listener, capture)) return
    const registration: Registration = {listener, capture, native: listener, cleanup: new AbortController()}
    if (given?.once === true) {
      // Called on the element it was added to, so `this` is that element.
      registration.native = function (this: EventTarget, event: Event) {
        forget(this, registration)
        call(listener, this, event)
      }
    }
    listeners.set(this, [...(listeners.get(this) ?? []), registration])
    Reflect.apply(add, this, [type, registration.native, options])
    if (given?.signal) {
      Reflect.apply(add, given.signal, [
        'abort',
        () => {
          forget(this, registration)
        },
        {once: true, signal: registration.cleanup.signal},
      ])
    }
  }
  EventTarget.prototype.removeEventListener = function (
    this: EventTarget,
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean | null,
  ) {
    const registration = listener && isClick(type) ? registered(this, listener, captureOf(options)) : undefined
    if (registration) forget(this, registration)
    Reflect.apply(remove, this, [type, registration?.native ?? listener, options])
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

/** Svelte 5's delegated handlers: a map of them by event type, under a symbol described `events`. */
function delegatedSvelteClick(element: Element): boolean {
  return Object.getOwnPropertySymbols(element).some(symbol => {
    if (symbol.description !== 'events') return false
    const handlers: unknown = Reflect.get(element, symbol)
    return typeof handlers === 'object' && handlers !== null && typeof Reflect.get(handlers, 'click') === 'function'
  })
}

/**
 * Whether the element itself handles a click: a listener added to it (`watchClickListeners`), an `onclick` handler, a
 * React `onClick` (React listens at its root and calls the element's own handler), or Solid's or Svelte's delegated
 * `$$click`, `__click` or Svelte 5's `events` map. What React adds to the root it renders into (marked `_reactListening…`), its listeners and
 * an empty `onclick`, is its delegation, not a handler of the root's own; and on an element React renders, its
 * current props say whether it handles a click, not the empty `onclick` React leaves there.
 */
export function listensForClicks(element: HTMLElement | SVGElement): boolean {
  const reactRoot = keyed(element, '_reactListening') !== undefined
  if (!reactRoot && (listeners.get(element)?.length ?? 0) > 0) return true
  // React sets an empty `onclick` on its root and on what it renders with `onClick`, and leaves it when the handler
  // goes: there, its props say.
  const reactOwned = reactRoot || keyed(element, '__reactProps$') !== undefined
  if (!reactOwned && typeof element.onclick === 'function') return true
  if (typeof reactHandler(element, 'onClick') === 'function' || typeof reactHandler(element, 'onClickCapture') === 'function') return true
  if (['$$click', '__click'].some(key => typeof Reflect.get(element, key) === 'function')) return true
  return delegatedSvelteClick(element)
}
