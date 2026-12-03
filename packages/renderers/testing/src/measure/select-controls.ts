// Controls that select an item and still take keyboard focus.
import {describe, visible} from './paint.js'

const candidates = '[aria-pressed], [data-projections-select], button[data-entity-id], [role="button"][data-entity-id]'

/**
 * Controls in the tab order that select an item: those that say whether it is selected (`aria-pressed`), those marked
 * as selecting (`data-projections-select`), and buttons that are the item themselves, in the tab order (a `tabIndex` of 0
 * or more and not disabled), whatever ARIA says. A control that is its own action (a toggle, a choice of revision) is
 * marked `data-projections-action` and passed by, as are inert and unseen ones. In a view where nothing can be
 * selected, there should be none.
 */
export function focusableSelectControls(): string[] {
  return [...document.querySelectorAll<HTMLElement | SVGElement>(candidates)]
    .filter(
      element =>
        element.tabIndex >= 0 &&
        !element.matches(':disabled') &&
        !element.closest('[data-projections-action], [inert]') &&
        visible(element),
    )
    .map(element => {
      const name = element.getAttribute('aria-label') ?? element.textContent.trim().replaceAll(/\s+/gu, ' ')
      return `${describe(element)}${name ? ` "${name.slice(0, 60)}"` : ''}`
    })
}
