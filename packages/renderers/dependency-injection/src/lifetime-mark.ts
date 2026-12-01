import {halfWidth, kindBaseline, labelBaseline} from './geometry.js'
import type {Lifetime} from './model.js'

/**
 * The lifetime mark: a small icon inset from the card's left side, beside the kind and name lines, of rounded blocks
 * stacked down its height, as many as the lifetime makes instances (`lifetimeBlocks`): one tall block for a singleton
 * (one per app), two for scoped (one per scope), four small ones for transient (one per injection), and one hollow
 * block for an implementation no registration resolves. `x` is its centre from the card's centre, `width` its width;
 * it runs from the kind line's cap height (`capHeight` above its baseline) to the name's baseline.
 */
export const lifetimeMark = {x: -halfWidth + 14, width: 7, gap: 2.5, radius: 2, capHeight: 9}
/** The lifetime mark's top and bottom on a card with one kind line and one name line, from the card's top. */
export const markSpan = {top: kindBaseline - lifetimeMark.capHeight, bottom: labelBaseline}

/** How many blocks a lifetime's mark stacks. */
const blockCount: Record<Lifetime, number> = {singleton: 1, scoped: 2, transient: 4, unknown: 1}

/** A mark's blocks as a repeating pattern: each `block` tall, one starting every `period`, from the mark's top. */
export interface LifetimePattern {
  block: number
  period: number
}

/** The pattern of a lifetime's mark `length` card units long: its blocks fill it exactly, a gap apart. */
export function lifetimePattern(lifetime: Lifetime, length: number): LifetimePattern {
  const count = blockCount[lifetime]
  const block = Math.max(0, (length - (count - 1) * lifetimeMark.gap) / count)
  return {block, period: block + lifetimeMark.gap}
}

/** A mark's pattern `local` of the way from one lifetime's to another's: exactly either at the ends. */
export function morphPattern(from: LifetimePattern, to: LifetimePattern, local: number): LifetimePattern {
  if (local <= 0) return from
  if (local >= 1) return to
  return {block: from.block + (to.block - from.block) * local, period: from.period + (to.period - from.period) * local}
}

/** The blocks a pattern draws down a mark `length` long, each its top from the mark's top and its height. */
export function lifetimeBlocks(pattern: LifetimePattern, length: number): {y: number; height: number}[] {
  const blocks: {y: number; height: number}[] = []
  if (pattern.period <= 0) return blocks
  for (let y = 0; y < length - 0.01 && blocks.length < 16; y += pattern.period) {
    const height = Math.min(pattern.block, length - y)
    if (height > 0.01) blocks.push({y, height})
  }
  return blocks
}
