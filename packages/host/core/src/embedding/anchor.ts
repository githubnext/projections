// Anchors: what an embedding page stores beside a comment to find its item again. To the embedder an anchor is an opaque,
// URL-safe string; here it is the projection's ID and an encoded target (`encodeTarget`), joined by a dot.
import {decodeTarget, encodeTarget} from '../targets/encoding.js'
import type {ProjectionTarget} from '../targets/target.js'
import {anchorMaxLength} from './constants.js'

/** What an anchor names: a target in one projection. */
export interface DecodedAnchor {
  projection: string
  target: ProjectionTarget
}

const encodePart = (text: string) => encodeURIComponent(text).replaceAll('.', '%2E')

/** The anchor of `target` in the projection `projection`: `<projection>.<encoded target>`. */
export function encodeAnchor(projection: string, target: ProjectionTarget): string {
  return `${encodePart(projection)}.${encodeTarget(target)}`
}

/**
 * The projection and target an anchor names, or `undefined` for anything else: a string longer than
 * `anchorMaxLength`, one that doesn't decode, or one that isn't written exactly as `encodeAnchor` writes it (so every
 * item has one anchor, and an anchor the embedder echoes back compares equal to the one it was sent).
 */
export function decodeAnchor(anchor: unknown): DecodedAnchor | undefined {
  if (typeof anchor !== 'string' || anchor.length === 0 || anchor.length > anchorMaxLength) return undefined
  const dot = anchor.indexOf('.')
  if (dot <= 0) return undefined
  let projection: string
  try {
    projection = decodeURIComponent(anchor.slice(0, dot))
  } catch {
    return undefined
  }
  const target = decodeTarget(anchor.slice(dot + 1))
  if (!target || encodeAnchor(projection, target) !== anchor) return undefined
  return {projection, target}
}
