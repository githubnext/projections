// Long values cut short at a word or identifier boundary, with an ellipsis.
import {textBreaks} from './wrap.js'

/**
 * `text` in at most `limit` characters, the ellipsis included: whole when it fits, else cut at its last break
 * opportunity (`textBreaks`: a space, after one of `, . _ / - :`, or before a capital inside a camelCase name) that
 * leaves room for the ellipsis, so it ends on a whole word or identifier segment (`orders.fulfillment.…`). A first word
 * longer than the limit is cut inside itself, as `wrapText` cuts one. Show the whole text where the reader can find
 * it: a tooltip, the details.
 */
export function cutAtBreak(text: string, limit: number): string {
  const room = Math.max(1, Math.floor(limit))
  if (text.length <= room) return text
  const at = textBreaks(text).findLast(index => text.slice(0, index).trimEnd().length <= room - 1)
  const kept = at === undefined ? text.slice(0, Math.max(1, room - 1)) : text.slice(0, at).trimEnd()
  return `${kept}…`
}

/**
 * A changed value's two sides in at most `limit` characters each, cut as `cutAtBreak` cuts them. When what they share
 * at their start would push where they differ out of sight, both start at the word they first differ in, after an
 * ellipsis: `create-issue max 1, only bug, documentation` and the same with `, priority` read `…documentation` and
 * `…documentation, priority`. Where that still hides the difference (a word longer than the room), each is an excerpt
 * around it instead.
 */
export function cutChange(before: string, after: string, limit: number): [string, string] {
  const room = Math.max(1, Math.floor(limit))
  if (before.length <= room && after.length <= room) return [before, after]
  let same = 0
  while (same < before.length && same < after.length && before.charAt(same) === after.charAt(same)) same++
  const start = same > room / 2 ? (textBreaks(before).findLast(index => index < same) ?? 0) : 0
  const from = (text: string) => (start > 0 ? `…${text.slice(start)}` : text)
  const cut = [cutAtBreak(from(before), room), cutAtBreak(from(after), room)] as const
  // Each side shows where they differ: past the text they share, or to its own end when that is where it stops.
  const reaches = (shown: string, text: string) => {
    const core = (start > 0 ? shown.slice(1) : shown).replace(/…$/u, '')
    const end = start + core.length
    return end > same || end === text.length
  }
  if (before === after || (reaches(cut[0], before) && reaches(cut[1], after))) return [cut[0], cut[1]]
  // A word longer than the room hides where they differ: an excerpt of each around it, inside the word.
  const excerpt = (text: string) => {
    const at = Math.max(0, Math.min(same - Math.floor((room - 2) / 2), text.length - (room - 2)))
    return `${at > 0 ? '…' : ''}${text.slice(at, at + room - 2)}${at + room - 2 < text.length ? '…' : ''}`
  }
  return [excerpt(before), excerpt(after)]
}
