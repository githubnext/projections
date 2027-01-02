// Whether a line break inside a word was the last resort: the word is wider than its whole line, so it breaks rather
// than running past its box (the text-breaks check passes such a break by).
import {overflowSlack} from '../constants.js'
import {hashRuns} from './text-cuts/shared.js'

const space = /\s/u

/**
 * The width lines are laid out in around an element, as drawn: its nearest box that lays out lines, less its padding,
 * scaled as the box is drawn (a stage fitted or zoomed), so it compares with characters' drawn boxes.
 */
export function lineRoom(element: Element): number {
  for (let node: Element | null = element; node; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (style.display === 'inline' || style.display === 'contents') continue
    const layout = node instanceof HTMLElement ? node.offsetWidth : 0
    const scale = layout > 0 ? node.getBoundingClientRect().width / layout : 1
    return (node.clientWidth - Number.parseFloat(style.paddingLeft) - Number.parseFloat(style.paddingRight)) * scale
  }
  return Number.POSITIVE_INFINITY
}

/**
 * Whether a break inside a word at `index` was the last resort: the word it falls in (the characters either side up to
 * where a line may break, `breaksWord`, or a space) is wider than the whole line it is laid out in (`room`, the line
 * room around the character the break is before), so no line could hold it and it breaks rather than running past its
 * box. `inWord` says whether a break before an index falls inside a word (the text-breaks check's `breaksWord`). Text
 * marked to break anywhere (`anywhere`, each character's marked element or none) runs to the spaces either side, and no
 * further than its own marked element: two marked runs side by side are two words. A break inside an opaque hash
 * (`hashRuns`) is never the last resort, whatever its width: a hash is cut, never broken.
 */
export function lastResort(
  text: string,
  boxes: readonly ({readonly width: number} | undefined)[],
  anywhere: readonly (object | undefined)[],
  where: {index: number; room: number; inWord: (index: number) => boolean},
): boolean {
  const {index, room, inWord} = where
  if (hashRuns(text).some(([start, end]) => index > start && index < end)) return false
  const unspaced = (at: number) => !space.test(text.charAt(at - 1)) && !space.test(text.charAt(at))
  const marked = (at: number) => anywhere[at] !== undefined && anywhere[at - 1] === anywhere[at]
  const joined = (at: number) => unspaced(at) && (marked(at) || inWord(at))
  let start = index
  while (start > 0 && joined(start)) start--
  let end = index
  while (end < text.length && joined(end + 1)) end++
  const width = boxes.slice(start, end + 1).reduce((sum, box) => sum + (box?.width ?? 0), 0)
  return width > room + overflowSlack
}
