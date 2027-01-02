// The fields of the embedder's messages, each checked whole against its cap (parse.ts reads the messages).
import {rendererLimits} from '@githubnext/projections-renderer-sdk/protocol'
import {themeSeedKeys} from '../theme-seed.js'
import {anchorMaxLength, requestIdMaxLength} from './constants.js'
import {annotationStates, type AnnotationState, type EmbeddingAnnotation, type EmbeddingSeed} from './protocol.js'

/** A plain object: what a structured clone of an object literal is. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const prototype: unknown = Object.getPrototypeOf(value)
  return prototype === Object.prototype || prototype === null
}

export const isText = (value: unknown, max: number): value is string => typeof value === 'string' && value.length > 0 && value.length <= max

/** Whether `record` has only `allowed` keys. */
export const only = (record: Record<string, unknown>, allowed: readonly string[]) => Object.keys(record).every(key => allowed.includes(key))

/** A request ID, when there is one: absent, or a short string. `undefined` when it is there and isn't one. */
export function requestId(value: unknown): {id?: string} | undefined {
  if (value === undefined) return {}
  return isText(value, requestIdMaxLength) ? {id: value} : undefined
}

const isCount = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 && value <= rendererLimits.annotationCount

const isState = (value: unknown): value is AnnotationState => annotationStates.some(state => state === value)

export function annotation(value: unknown): EmbeddingAnnotation | undefined {
  if (!isRecord(value) || !only(value, ['anchor', 'count', 'state', 'label'])) return undefined
  const {anchor, count, state, label} = value
  if (!isText(anchor, anchorMaxLength)) return undefined
  if (count !== undefined && !isCount(count)) return undefined
  if (state !== undefined && !isState(state)) return undefined
  if (label !== undefined && !isText(label, rendererLimits.annotationLabel)) return undefined
  return {
    anchor,
    ...(isCount(count) ? {count} : {}),
    ...(isState(state) ? {state} : {}),
    ...(label === undefined ? {} : {label}),
  }
}

/** Every item of `value` parsed by `item`, or `undefined` when it isn't a list of at most `max` that all parse. */
export function list<T>(value: unknown, max: number, item: (value: unknown) => T | undefined): T[] | undefined {
  if (!Array.isArray(value) || value.length > max) return undefined
  const parsed: T[] = []
  for (const entry of value) {
    const one = item(entry)
    if (one === undefined) return undefined
    parsed.push(one)
  }
  return parsed
}

/** One seed mode of a `theme` message's `seed`: only a theme seed's keys, each a short string. */
function seedMode(value: unknown): Record<string, string> | undefined {
  if (!isRecord(value)) return undefined
  const checked: [string, string][] = []
  for (const [key, text] of Object.entries(value)) {
    if (!(themeSeedKeys as readonly string[]).includes(key) || !isText(text, rendererLimits.tokenLength)) return undefined
    checked.push([key, text])
  }
  // As own properties, so no name reaches a prototype.
  return Object.fromEntries(checked)
}

/**
 * A `theme` message's `seed`: `light`, `dark` or both, and nothing else, each a seed mode (`seedMode`). Whether its
 * values are colors and font families is the theme's call (`embeddingThemeSeed`).
 */
export function themeSeed(value: unknown): EmbeddingSeed | undefined {
  if (!isRecord(value) || !only(value, ['light', 'dark'])) return undefined
  const seed: EmbeddingSeed = {}
  for (const mode of ['light', 'dark'] as const) {
    if (value[mode] === undefined) continue
    const checked = seedMode(value[mode])
    if (!checked) return undefined
    seed[mode] = checked
  }
  return seed
}
