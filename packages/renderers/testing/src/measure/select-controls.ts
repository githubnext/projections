// Controls that select an item and still take keyboard focus.
import {describe, visible} from './paint.js'

const focusable = '[tabindex]:not([tabindex^="-"]), button:not([disabled]), a[href], input, select, textarea, summary'

/**
 * Controls in the tab order that select an item: those that say whether it is selected (`aria-pressed`), those marked
 * as selecting (`data-projections-select`), and buttons that are the item themselves. A control that is its own action
 * (a toggle, a choice of revision) is marked `data-projections-action` and passed by, as are disabled, inert and unseen
 * ones. In a view where nothing can be selected, there should be none.
 */
export function focusableSelectControls(): string[] {
  return [...document.querySelectorAll(focusable)]
    .filter(
      element =>
        !element.closest('[data-projections-action], [inert], [aria-disabled="true"]') &&
        (element.hasAttribute('aria-pressed') ||
          element.hasAttribute('data-projections-select') ||
          (element.hasAttribute('data-entity-id') && (element.tagName === 'BUTTON' || element.getAttribute('role') === 'button'))) &&
        visible(element),
    )
    .map(element => {
      const name = element.getAttribute('aria-label') ?? element.textContent.trim().replaceAll(/\s+/gu, ' ')
      return `${describe(element)}${name ? ` "${name.slice(0, 60)}"` : ''}`
    })
}
