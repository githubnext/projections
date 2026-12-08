// Validating a renderer's paint acknowledgement (`rendered`).
import type {RendererMessage} from './messages.js'
import {frameSize} from './positions.js'
import {envelopeKeys, finite, isGeneration, keys} from './validation.js'

/** A `rendered` message: its progress, and the `generation` and frame `size` it carries when it carries them. */
export function rendered(message: Record<string, unknown>): RendererMessage | undefined {
  if (!keys(message, [...envelopeKeys, 'progress', 'generation', 'size']) || !finite(message.progress)) return undefined
  if (message.progress < 0 || message.progress > 1) return undefined
  if (message.generation !== undefined && !isGeneration(message.generation)) return undefined
  const size = message.size === undefined ? undefined : frameSize(message.size)
  if (message.size !== undefined && !size) return undefined
  return {
    type: 'rendered',
    progress: message.progress,
    ...(message.generation === undefined ? {} : {generation: message.generation}),
    ...(size ? {size} : {}),
  }
}
