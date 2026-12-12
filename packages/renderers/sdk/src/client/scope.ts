// The IDs a renderer's `scope` message carries.
import {rendererLimits} from '../protocol.js'
import {envelopeRoom} from '../constants.js'

/**
 * A `scope` message's IDs: the non-empty ones of at most `rendererLimits.textLength` characters, in order, as many as
 * fit `rendererLimits.filterIds` and, with the envelope, `rendererLimits.messageBytes`.
 */
export function fittingIds(ids: readonly string[]): string[] {
  let room = rendererLimits.messageBytes - envelopeRoom
  const kept: string[] = []
  for (const id of ids) {
    if (typeof id !== 'string' || !id || id.length > rendererLimits.textLength) continue
    room -= JSON.stringify(id).length + 1
    if (room < 0 || kept.length === rendererLimits.filterIds) break
    kept.push(id)
  }
  return kept
}
