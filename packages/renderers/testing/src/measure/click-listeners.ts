// Which elements listen for clicks themselves, so a check can find a control by what it does, not only by its markup.

/** The listeners the renderer document added for clicks, by the element they were added to (`watchClickListeners`). */
const listeners = new WeakMap<EventTarget, Set<EventListenerOrEventListenerObject>>()
let watching = false

/** Whether a listener's event type is a click. */
const isClick = (type: string) => type === 'click'

/**
 * Records every click listener the renderer document adds to an element from now on (`addEventListener`), and forgets
 * one it removes, so `listensForClicks` can find them. The check probe calls it as it is injected, before the
 * renderer's own scripts run.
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
    if (listener && isClick(type)) {
      const added = listeners.get(this) ?? new Set()
      added.add(listener)
      listeners.set(this, added)
    }
    Reflect.apply(add, this, [type, listener, options])
  }
  EventTarget.prototype.removeEventListener = function (
    this: EventTarget,
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean,
  ) {
    if (listener && isClick(type)) listeners.get(this)?.delete(listener)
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
  if (!reactRoot && ((listeners.get(element)?.size ?? 0) > 0 || typeof element.onclick === 'function')) return true
  if (typeof reactHandler(element, 'onClick') === 'function' || typeof reactHandler(element, 'onClickCapture') === 'function') return true
  return ['$$click', '__click'].some(key => typeof Reflect.get(element, key) === 'function')
}
