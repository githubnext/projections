// Controls drawn in a still image, where nothing can be pressed.
import {describe, visible} from './paint.js'
import {quotedName} from '../constants.js'

/**
 * What only acts: marked as a control (`data-projections-control`, as the kit marks the controls it draws), its own
 * action rather than selection (`data-projections-action`), one that opens or expands something, or a native control.
 */
const controls = [
  '[data-projections-control]',
  '[data-projections-action]',
  '[aria-expanded]',
  '[aria-haspopup]',
  'button',
  '[role="button"]',
  'a[href]',
  'summary',
  'input',
  'select',
  'textarea',
].join(', ')

/** An item drawn as its own button, which a still shows as the item it is: its card, row or value, never a control. */
const item = '[data-entity-id], [aria-pressed], [data-projections-select]'

/**
 * The controls a frame draws that a person could only act on, which a still image shouldn't show: anything marked
 * `data-projections-control` or `data-projections-action`, anything that opens or expands something (`aria-expanded`,
 * `aria-haspopup`), and native
 * controls (buttons, links, form fields), apart from an item drawn as its own button that opens nothing. Inert and
 * unseen ones are passed by. In a static medium (`RendererEnvironment.medium`), there should be none.
 */
export function stillControls(): string[] {
  return [...document.querySelectorAll<HTMLElement | SVGElement>(controls)]
    .filter(element => {
      if (element.closest('[inert]') || !visible(element)) return false
      const opens = element.matches('[data-projections-control], [data-projections-action], [aria-expanded], [aria-haspopup]')
      return opens || !element.matches(item)
    })
    .map(element => {
      const name =
        element.getAttribute('aria-label') ?? element.getAttribute('title') ?? element.textContent.trim().replaceAll(/\s+/gu, ' ')
      return `${describe(element)}${name ? ` "${name.slice(0, quotedName)}"` : ''}`
    })
}
