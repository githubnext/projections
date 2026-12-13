// The renderer's `drawn` message: how much of the comparison its picture draws (`DrawnSize`).
import type {DrawnSize, RendererMessage} from './messages.js'
import {envelopeKeys, keys} from './validation.js'

/** The first renderer SDK release with which renderers say what they draw (`drawn`) with every paint. */
export const drawnSinceSdk = '0.4.0'

/**
 * Why a renderer most likely painted without saying what it draws, and what to do. A bundle doesn't record the SDK it
 * was built with, so this names the likely cause rather than a detected one: a bundle built with an SDK before
 * `drawnSinceSdk`, which neither sends `drawn` nor has the kit's components report it. Hosts show it in their renderer
 * diagnostic, and the `drawn-reported` check in its failure.
 */
export const drawnRemedy =
  `Most likely its bundle was built with a renderer SDK before ${drawnSinceSdk}, which didn't send it: rebuild the bundle against the current SDK, ` +
  "and a kit renderer then reports what the kit's cards, tables, groups and folds draw. A renderer on the SDK alone also calls " +
  '`client.drawn({items, changes})` for each document before acknowledging its paint.'

const count = (value: unknown): value is number => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0

/** A valid `DrawnSize`: two counts, none of them negative, with no more `changes` than `items`. */
export function isDrawnSize(value: {items: unknown; changes: unknown}): value is DrawnSize {
  return count(value.items) && count(value.changes) && value.changes <= value.items
}

/**
 * A size as the client sends it: each count a whole number, none negative, and `changes` no more than `items` (a
 * picture can't draw more changes than it draws).
 */
export function fittingDrawnSize(size: DrawnSize): DrawnSize {
  const whole = (value: number) => (Number.isFinite(value) ? Math.min(Number.MAX_SAFE_INTEGER, Math.max(0, Math.round(value))) : 0)
  const items = whole(size.items)
  return {items, changes: Math.min(items, whole(size.changes))}
}

export function drawn(message: Record<string, unknown>): RendererMessage | undefined {
  if (!keys(message, [...envelopeKeys, 'items', 'changes'])) return undefined
  const size = {items: message.items, changes: message.changes}
  return isDrawnSize(size) ? {type: 'drawn', items: size.items, changes: size.changes} : undefined
}
