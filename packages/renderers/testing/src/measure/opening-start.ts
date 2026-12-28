// Where a renderer opens outside its zoomable canvases: the scroll containers away from their start, and the changes in
// view (`opening`).
import type {OpeningMeasurement} from '../types.js'
import {visuallyHidden, visible, describe} from './paint.js'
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
 * how many the viewport shows in part.
 */
export function documentChanges(root: Element): OpeningMeasurement['changes'] {
  const changed = new Set(
    [...root.querySelectorAll('[data-change]')]
      .filter(mark => !mark.closest('[data-zoom]'))
      .map(mark => mark.closest('[data-entity-id]'))
      .filter((entity): entity is Element => entity !== null && visible(entity) && !visuallyHidden(entity, getComputedStyle(entity))),
  )
  const inView = [...changed].filter(entity => {
    const rect = entity.getBoundingClientRect()
    return rect.width > 0 && rect.height > 0 && rect.right > 0 && rect.left < innerWidth && rect.bottom > 0 && rect.top < innerHeight
  })
  return {count: changed.size, inView: inView.length}
}
