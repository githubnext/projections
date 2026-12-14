// The view a kit renderer opens on: the first item it was asked to focus scrolled into view, placed again for the
// frame's final size until the view is moved otherwise (`useOpeningReveal`).
import {useEffect, useMemo, type RefObject} from 'react'
import {afterPaint, type RendererClient} from '@githubnext/projections-renderer-sdk/client'
import {openingRevealDepth} from '../../constants.js'
import {placedAttribute} from '../../focus.js'
import {inputEvents, scrollKeys} from '../zoom.js'
import {aliasesOf} from './focus.js'

/** What a renderer hears from its host: here, whether the host scrolls its view (scroll sync) or reveals a selection. */
export type HostMessages = Pick<RendererClient, 'subscribe'>

/**
 * Opens a list on what it was asked to focus: once a document (or a new focus request) is painted, the first focused
 * element in document order that is out of view is scrolled to, a fifth of the way down its scroll container, so the
 * rows before it give it context. Where no focused item is drawn, the first of `containers` that is (`focusContainers`:
 * the items that hold a focused one, nearest first) is scrolled to instead. Content in a container that places its own
 * view (`placedAttribute`) is left alone.
 *
 * Until the view is moved otherwise (the person scrolls it, as `useScrollAnchor` counts their input, or the host
 * scrolls it to mirror another pane or reveals a selection in it, as `host` says), it is placed again whenever the frame
 * settles to another size: from where the opening found it, for the size it has now. So it depends only on the size it
 * ends at: a frame still short as it loads (a host that sizes it later, or a hugging card before its renderer asks for
 * its height) hides a row its final size shows, and a scroll made for the short frame, clamped as the frame grew, left
 * the list opened at its end.
 */
export function useOpeningReveal(
  root: RefObject<HTMLElement | null>,
  ids: ReadonlySet<string> | undefined,
  key: unknown,
  containers: readonly string[] = [],
  host?: HostMessages,
): void {
  const wanted = useMemo(() => (ids ? [...ids].toSorted().join('\n') : ''), [ids])
  const fallback = containers.join('\n')
  useEffect(() => {
    const element = root.current
    const view = element?.ownerDocument.defaultView
    if (!element || !view || !wanted) return undefined
    // The containers the last placement scrolled, and where each was before it.
    let placed: Scrolled[] = []
    let moved = false
    const place = () => {
      if (moved) return
      for (const {scroller, from} of placed) {
        scroller.scrollTop = from.top
        scroller.scrollLeft = from.left
      }
      const items = [...element.querySelectorAll('[data-entity-id]')].filter(item => !item.closest(`[${placedAttribute}]`))
      // An item a fold presents (`data-entity-aliases`) is found on the fold. Each item is read once, against sets.
      const focused = new Set(wanted.split('\n'))
      const named = (item: Element) =>
        focused.has(item.getAttribute('data-entity-id') ?? '') || aliasesOf(item).some(alias => focused.has(alias))
      const target = items.find(named) ?? nearestContainer(items, fallback)
      placed = target ? scrollOpen(target) : []
    }
    let cancel = afterPaint(place, view)
    const placeAgain = () => {
      cancel()
      cancel = afterPaint(place, view)
    }
    const observer = new ResizeObserver(placeAgain)
    observer.observe(element)
    view.addEventListener('resize', placeAgain)
    const stop = () => {
      moved = true
    }
    // The person's input anywhere in the document, which a kit list scrolls (a key on its body included), as
    // `useScrollAnchor` counts it: a key that scrolls, never another.
    const document = element.ownerDocument
    const onInput = (event: Event) => {
      if (!(event instanceof KeyboardEvent) || scrollKeys.has(event.key)) stop()
    }
    for (const type of inputEvents) document.addEventListener(type, onInput, {capture: true, passive: true})
    const unsubscribe = host?.subscribe(message => {
      if (message.type === 'scroll' || (message.type === 'select' && message.id !== null)) stop()
    })
    return () => {
      cancel()
      observer.disconnect()
      view.removeEventListener('resize', placeAgain)
      for (const type of inputEvents) document.removeEventListener(type, onInput, {capture: true})
      unsubscribe?.()
    }
  }, [root, wanted, fallback, key, host])
}

/** A scroll container an opening placement scrolled, and where it was before. */
interface Scrolled {
  scroller: Element
  from: {top: number; left: number}
}

/**
 * The first drawn item, in `containers`' order (nearest first, newline-separated), that holds what a focus names:
 * each container's items found in one pass.
 */
function nearestContainer(items: readonly Element[], containers: string): Element | undefined {
  if (!containers) return undefined
  const order = containers.split('\n')
  const drawn = new Map<string, Element>()
  const wanted = new Set(order)
  for (const item of items) {
    for (const id of [item.getAttribute('data-entity-id') ?? '', ...aliasesOf(item)]) {
      if (wanted.has(id) && !drawn.has(id)) drawn.set(id, item)
    }
  }
  return order.map(id => drawn.get(id)).find(item => item !== undefined)
}

/**
 * Scrolls each container that hides `target` so it sits a fifth of the way down (and in view across): the containers it
 * scrolled, with where each was and where it put it.
 */
function scrollOpen(target: Element): Scrolled[] {
  const document = target.ownerDocument
  const view = document.defaultView
  const scrolled: Scrolled[] = []
  if (!view) return scrolled
  for (
    let scroller = scrollerOf(view, target);
    scroller;
    scroller = scroller === document.scrollingElement ? null : scrollerOf(view, scroller)
  ) {
    const rect = target.getBoundingClientRect()
    const port =
      scroller === document.scrollingElement
        ? {top: 0, left: 0, width: view.innerWidth, height: view.innerHeight}
        : (() => {
            const box = scroller.getBoundingClientRect()
            return {
              top: box.top + scroller.clientTop,
              left: box.left + scroller.clientLeft,
              width: scroller.clientWidth,
              height: scroller.clientHeight,
            }
          })()
    const from = {top: scroller.scrollTop, left: scroller.scrollLeft}
    if (rect.top < port.top || rect.bottom > port.top + port.height) {
      scroller.scrollTop += rect.top - port.top - port.height * openingRevealDepth
    }
    if (rect.left < port.left || rect.right > port.left + port.width) {
      scroller.scrollLeft += rect.left - port.left - port.width * openingRevealDepth
    }
    if (scroller.scrollTop !== from.top || scroller.scrollLeft !== from.left) scrolled.push({scroller, from})
  }
  return scrolled
}

/** The nearest ancestor that scrolls, up to the document's scrolling element. */
function scrollerOf(view: Window, element: Element): Element | null {
  const document = element.ownerDocument
  for (let parent = element.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = view.getComputedStyle(parent)
    const scrolls = (value: string) => value === 'auto' || value === 'scroll'
    if (
      (scrolls(style.overflowY) && parent.scrollHeight > parent.clientHeight + 1) ||
      (scrolls(style.overflowX) && parent.scrollWidth > parent.clientWidth + 1)
    ) {
      return parent
    }
  }
  return document.scrollingElement
}
