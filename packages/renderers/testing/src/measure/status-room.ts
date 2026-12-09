// Room a renderer reserves for change status (probe call `statusRoom`).
import {describe, visible} from './paint.js'

/** What marks reserved room for change status: the kit's footer band, status cell and glyph (`data-change-footer`). */
const statusRoomSelector = '[data-change-footer]'

/**
 * Every visible element that reserves room for change status and takes space, each described with its size in CSS px.
 * In a single extraction nothing has a status, so any is blank room: at a card's foot, an inset twice its top.
 */
export function statusRoom(): string[] {
  return [...document.querySelectorAll(statusRoomSelector)].flatMap(element => {
    if (!visible(element)) return []
    const {width, height} = element.getBoundingClientRect()
    return width > 0 && height > 0
      ? [`${describe(element.closest('[data-entity-id]') ?? element)} (${Math.round(width)}×${Math.round(height)}px)`]
      : []
  })
}
