// Where a renderer opens outside its zoomable canvases: the scroll containers away from their start, and the changes in
// view (`opening`).
import type {OpeningMeasurement} from '../types.js'
import {visuallyHidden, visible, describe} from './paint.js'
import {clippedRect} from './in-view.js'
import {openingListed} from '../constants.js'

/**
 * The scroll containers under `root`, other than the document and a zoomable canvas (`data-zoom`, which `opening`
 * measures), scrolled more than a pixel away from their start, described with their offsets (at most a few).
 */
export function scrolledAway(root: Element): string[] {
  return [...root.querySelectorAll<HTMLElement>('*')]
    .filter(element => element !== document.scrollingElement && !element.closest('[data-zoom]'))
    .filter(element => Math.abs(element.scrollTop) > 1 || Math.abs(element.scrollLeft) > 1)
    .slice(0, openingListed)
    .map(element => `${describe(element)} scrolled to [${Math.round(element.scrollLeft)}, ${Math.round(element.scrollTop)}]`)
}

/**
 * The changed entities drawn under `root` outside a zoomable canvas, each the nearest entity (`data-entity-id`) round a
 * `data-change` mark, or marked itself (a card's status tab or a changed value's pill marks its card): how many, and
 * how many show in part, in the viewport and in every box round them that clips or scrolls its overflow.
 */
export function documentChanges(root: Element): OpeningMeasurement['changes'] {
  const changed = new Set(
    [...root.querySelectorAll('[data-change]')]
      .filter(mark => !mark.closest('[data-zoom]'))
      .map(mark => mark.closest('[data-entity-id]'))
      .filter((entity): entity is Element => entity !== null && visible(entity) && !visuallyHidden(entity, getComputedStyle(entity))),
  )
  // Shown in part: its box, cut to every box round it that clips or scrolls its overflow, then to the viewport.
  const inView = [...changed].filter(entity => {
    const [left, top, right, bottom] = clippedRect(entity.getBoundingClientRect(), entity.parentElement)
    return Math.min(right, innerWidth) > Math.max(left, 0) && Math.min(bottom, innerHeight) > Math.max(top, 0)
  })
  return {count: changed.size, inView: inView.length}
}
