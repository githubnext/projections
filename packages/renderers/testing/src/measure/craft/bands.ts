// Card-level change status outside the kit's status primitives (probe call `craft`): status words in a unit that no kit
// band, status cell or chip holds, read from the markers the kit's primitives carry (`data-projections-surface`).
import {describe} from '../paint.js'
import {shown} from './shared.js'
import {offSystem} from '../off-system.js'

/** The kit primitives that hold status words: a card's or group's band, a row's status cell, a chip and its tab. */
const held = '[data-projections-surface="band"], [data-projections-surface="status"], [data-projections-surface="chip"]'

/**
 * Status words (`pk-status-text`, and `pk-svg-status` in SVG) in a unit (`data-entity-id`, `data-projections-unit`)
 * that no kit band, status cell or chip holds: a renderer's own status, wherever it sits in the card, outside subtrees
 * off the design system (`offSystem`).
 */
export function looseStatuses(root: Element): {card: string; status: string}[] {
  const found: {card: string; status: string}[] = []
  const exempt = offSystem(root)
  for (const words of root.querySelectorAll('.pk-status-text, .pk-svg-status')) {
    if (words.closest(held) || exempt(words) || !words.textContent.trim() || !shown(words)) continue
    const card = words.parentElement?.closest('[data-entity-id], [data-projections-unit]')
    if (!card) continue
    found.push({card: describe(card), status: describe(words.parentElement ?? words)})
  }
  return found
}
