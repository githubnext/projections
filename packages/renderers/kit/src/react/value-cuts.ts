// How `ValueChange` cuts a value, or a change's two values: to a limit, or whole where a line holds them.
import type {ReactNode} from 'react'
import {cutAtBreak, cutChange} from '../cut.js'
import {textSegments} from '../wrap.js'
import {changeLead, valueChangeLimit} from '../constants.js'

/**
 * A value as `ValueChange` shows it: a string over `limit` characters cut at a word or identifier boundary
 * (`cutAtBreak`), with the whole string for its tooltip; anything else as it is.
 */
export function cut(value: ReactNode, limit: number | false): {shown: ReactNode; whole?: string; excerpt?: true} {
  if (typeof value !== 'string' || limit === false) return {shown: value}
  const shown = cutAtBreak(value, limit)
  return shown === value ? {shown} : {shown, whole: value}
}

export type Cut = ReturnType<typeof cut>

/** Where the segment (`textSegments`) of `text` that holds the character at `index` starts, and the segment, trimmed. */
function segmentAt(text: string, index: number): {start: number; word: string} | undefined {
  let start = 0
  for (const segment of textSegments(text)) {
    if (index < start + segment.length) return {start, word: segment.trim()}
    start += segment.length
  }
  return undefined
}

/**
 * A change's two values shown whole (`ValueChange` with no `limit`), unless they first differ, further in than
 * `changeLead` characters, inside a word longer than `valueChangeLimit` (the length a value was cut at by default):
 * `BreakableText` sets such a word whole and cuts it at its line's end, so a narrow line would cut both before the
 * difference, and they would read alike. Then each is an excerpt from `changeLead` characters before it, which shows it
 * at any width, the whole value in its tooltip; the wrap-before-cut check passes an excerpt by (`excerptMark`). A
 * shorter word shows whole, as it did under the old default.
 */
export function wholeChange(before: ReactNode, after: ReactNode): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string') return [{shown: before}, {shown: after}]
  const same = sharedStart(before, after)
  const hides = [before, after].some(text => {
    const found = segmentAt(text, same)
    return found !== undefined && found.word.length > valueChangeLimit && same - found.start > changeLead
  })
  if (!hides) return [{shown: before}, {shown: after}]
  const from = same - changeLead
  const excerpt = (text: string): Cut => ({shown: `…${text.slice(from)}`, whole: text, excerpt: true})
  return [excerpt(before), excerpt(after)]
}

/**
 * A change's two values as `ValueChange` shows them: two strings over `limit` cut together, from the word where they
 * first differ when what they share would hide it (`cutChange`); anything else each as `cut` cuts it. A side that
 * starts past what the two share is an excerpt (`excerpt`), as a diff card's excerpt of a long change is.
 */
export function cutBoth(before: ReactNode, after: ReactNode, limit: number | false): [Cut, Cut] {
  if (typeof before !== 'string' || typeof after !== 'string' || limit === false) return [cut(before, limit), cut(after, limit)]
  const [was, now] = cutChange(before, after, limit)
  const side = (shown: string, whole: string): Cut => {
    if (shown === whole) return {shown}
    return shown.startsWith('…') && !whole.startsWith('…') ? {shown, whole, excerpt: true} : {shown, whole}
  }
  return [side(was, before), side(now, after)]
}

/** How many characters two texts share at their start. */
export function sharedStart(a: string, b: string): number {
  let at = 0
  while (at < a.length && at < b.length && a.charAt(at) === b.charAt(at)) at++
  return at
}
