// The renderer's `drawn` message: how much of the comparison its picture draws (`DrawnSize`).
import type {DrawnSize, RendererMessage} from './messages.js'
import {envelopeKeys, keys} from './validation.js'

/** The first renderer SDK release with which renderers say what they draw (`drawn`) with every paint. */
export const drawnSinceSdk = '0.4.0'

/**
 * The `<meta>` name under which a renderer bundle records the renderer SDK it was built with
 * (`<meta name="projections-renderer-sdk" content="0.12.1">`): the SDK's build writes it, and the `drawn-reported`
 * check reads it to tell a bundle built before `drawnSinceSdk` from a renderer that drew nothing it reports.
 */
export const sdkVersionMeta = 'projections-renderer-sdk'

/**
 * Whether an SDK release (`0.3.2`, `0.12.1-dev.21c523a`) came before `drawnSinceSdk`, by its release numbers;
 * `undefined` for a version it can't read.
 */
export function sdkBeforeDrawn(version: string): boolean | undefined {
  const release = (text: string) => /^(\d+)\.(\d+)\.(\d+)/u.exec(text.trim())?.slice(1).map(Number)
  const [given, since] = [release(version), release(drawnSinceSdk)]
  if (!given || !since) return undefined
  const differs = given.findIndex((part, index) => part !== since[index])
  return differs >= 0 && (given[differs] ?? 0) < (since[differs] ?? 0)
}

/**
 * Why a renderer most likely painted without saying what it draws, and what to do, when nothing says which SDK its
 * bundle was built with (one built before the SDK recorded it in `sdkVersionMeta`): a bundle built with an SDK before
 * `drawnSinceSdk`, which neither sends `drawn` nor has the kit's components report it. Hosts show it in their renderer
 * diagnostic, and the `drawn-reported` check in its failure for such a bundle.
 */
export const drawnRemedy =
  `Most likely its bundle was built with a renderer SDK before ${drawnSinceSdk}, which didn't send it: rebuild the bundle against the current SDK, ` +
  "and a kit renderer then reports what the kit's cards, tables, groups and folds draw. A renderer on the SDK alone also calls " +
  '`client.drawn({items, changes})` for each document before acknowledging its paint.'

const count = (value: unknown): value is number => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0

/**
 * A valid `DrawnSize`: two counts, none of them negative, with no more `changes` than `items`, and `focused`, when
 * present, a boolean.
 */
export function isDrawnSize(value: {items: unknown; changes: unknown; focused?: unknown}): value is DrawnSize {
  const focused = value.focused === undefined || typeof value.focused === 'boolean'
  return count(value.items) && count(value.changes) && value.changes <= value.items && focused
}

/**
 * A size as the client sends it: each count a whole number, none negative, and `changes` no more than `items` (a
 * picture can't draw more changes than it draws).
 */
export function fittingDrawnSize(size: DrawnSize): DrawnSize {
  const whole = (value: number) => (Number.isFinite(value) ? Math.min(Number.MAX_SAFE_INTEGER, Math.max(0, Math.round(value))) : 0)
  const items = whole(size.items)
  const fitting = {items, changes: Math.min(items, whole(size.changes))}
  return typeof size.focused === 'boolean' ? {...fitting, focused: size.focused} : fitting
}

export function drawn(message: Record<string, unknown>): RendererMessage | undefined {
  if (!keys(message, [...envelopeKeys, 'items', 'changes', 'focused'])) return undefined
  const size = {items: message.items, changes: message.changes, focused: message.focused}
  if (!isDrawnSize(size)) return undefined
  const counts = {type: 'drawn', items: size.items, changes: size.changes} as const
  return size.focused === undefined ? counts : {...counts, focused: size.focused}
}
