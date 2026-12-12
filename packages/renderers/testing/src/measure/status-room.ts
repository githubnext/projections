// Room a renderer reserves for change status (probe call `statusRoom`).
import {describe} from './paint.js'

/** What marks reserved room for change status: the kit's footer band, status cell and glyph (`data-change-footer`). */
const statusRoomSelector = '[data-change-footer]'

/**
 * Every element that reserves room for change status and takes layout space, along either axis, each described with its
 * size in CSS px. Hidden paint (`visibility: hidden`, `opacity: 0`) still holds its space, so it counts; what isn't part
 * of the view (an `inert` measuring scaffold) doesn't. In a single extraction nothing has a status, so any is blank room.
 */
export function statusRoom(): string[] {
  return [...document.querySelectorAll(statusRoomSelector)].flatMap(element => {
    if (element.closest('[inert]')) return []
    const {width, height} = element.getBoundingClientRect()
    if (width <= 0 && height <= 0) return []
    return [`${describe(element.closest('[data-entity-id]') ?? element)} (${Math.round(width)}×${Math.round(height)}px)`]
  })
}
