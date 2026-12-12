// The details a renderer's `details` message carries, fitted to the protocol's limits.
import {envelopeRoom, rendererLimits} from '../constants.js'
import type {DetailsItem, RendererDetails} from '../protocol/details.js'

/** A string cut to `max` characters, ending with an ellipsis when cut. */
const cut = (value: string, max: number) => (value.length <= max ? value : `${value.slice(0, max - 1)}…`)

/** An item with its text cut to the limits. */
function fittingItem(item: DetailsItem): DetailsItem {
  const long = rendererLimits.textLength
  const before = item.before === undefined ? {} : {before: cut(item.before, long)}
  if (item.type === 'field') return {...item, label: cut(item.label, rendererLimits.detailsLabel), value: cut(item.value, long), ...before}
  return {...item, text: cut(item.text, long), ...before}
}

/**
 * Details as the client sends them: as many sections and items as the limits allow, their text cut to its limits
 * (ending with an ellipsis), and items dropped from the end until the message fits `rendererLimits.messageBytes`.
 */
export function fittingDetails(given: RendererDetails): RendererDetails {
  const sections = given.sections.slice(0, rendererLimits.detailsSections).map(section => ({
    ...(section.title === undefined ? {} : {title: cut(section.title, rendererLimits.detailsLabel)}),
    items: section.items.slice(0, rendererLimits.detailsItems).map(fittingItem),
  }))
  const fitted = {id: given.id, sections}
  const room = rendererLimits.messageBytes - envelopeRoom
  // Measured once, then less each item or section dropped (without the comma before it, so the measure never
  // understates the message): a report of thousands of items is fitted in one pass.
  let length = JSON.stringify(fitted).length
  while (length > room) {
    const last = fitted.sections.at(-1)
    if (!last) break
    const item = last.items.pop()
    if (item === undefined) length -= JSON.stringify(fitted.sections.pop()).length
    else length -= JSON.stringify(item).length
  }
  return fitted
}
