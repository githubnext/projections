// An index's columns change drawn as the list it is (the kit's `listChange`): `(sort_path) → (sort_path, +id)`.
import {listChange, type ListChange} from '@githubnext/projections-renderer-kit'
import {signRoom, wrapCut} from './wrap.js'

/**
 * What a part of a drawn list change is: punctuation, the room for an item's sign (its change's icon, which the item's
 * mark draws), or an item (marked when the list gained or lost it).
 */
export interface ListFragment {
  text: string
  role: 'punctuation' | 'sign' | 'item'
  change?: 'added' | 'removed' | undefined
  /** The item it belongs to, in its list: a sign and its item, or the two parts of an item a line break splits, share it. */
  item?: number | undefined
}

/**
 * Between the Before list and the After one. Its space is no-break: the arrow ends the Before list's line, so a line
 * never starts with it.
 */
const arrow = '\u00a0→ '

/**
 * A list change as the text it is drawn as, and its fragments in order: each list in parentheses, the items comma
 * separated, a marked item led by the room for its sign, and an arrow between the lists. The text is what the layout measures and
 * wraps (text.ts breaks it between items before it breaks inside one); the view slices the fragments by its lines.
 */
export function listChangeText(change: ListChange): {text: string; fragments: ListFragment[]} {
  const fragments: ListFragment[] = []
  let item = 0
  const list = (items: ListChange['before']) => {
    fragments.push({text: '(', role: 'punctuation'})
    items.forEach((entry, index) => {
      if (index) fragments.push({text: ', ', role: 'punctuation'})
      if (entry.change) fragments.push({text: signRoom, role: 'sign', change: entry.change, item})
      // An item's own spaces don't break (`created_at DESC`): a line breaks between items first.
      fragments.push({text: entry.text.replaceAll(' ', '\u00a0'), role: 'item', change: entry.change, item})
      item++
    })
    fragments.push({text: ')', role: 'punctuation'})
  }
  list(change.before)
  fragments.push({text: arrow, role: 'punctuation'})
  list(change.after)
  return {text: fragments.map(fragment => fragment.text).join(''), fragments}
}

/**
 * The fragments each line draws, for the lines the layout broke the text into: a fragment a break falls inside is
 * split, each part keeping its item and mark. Where the layout cut the text short (`wrapCut`: an item wider than a whole
 * line), the last line ends in the layout's ellipsis, after the part of the text it shows.
 */
export function listChangeLines(fragments: readonly ListFragment[], lines: readonly string[]): ListFragment[][] {
  const result: ListFragment[][] = []
  let index = 0,
    offset = 0
  const cut = wrapCut(fragments.map(fragment => fragment.text).join(''), lines)
  for (const [at, line] of lines.entries()) {
    const drawn: ListFragment[] = []
    const ellipsis = cut && at === lines.length - 1
    let left = ellipsis ? line.length - 1 : line.length
    for (let fragment = fragments[index]; left > 0 && fragment; fragment = fragments[index]) {
      const take = Math.min(left, fragment.text.length - offset)
      drawn.push({...fragment, text: fragment.text.slice(offset, offset + take)})
      left -= take
      offset += take
      if (offset === fragment.text.length) {
        index++
        offset = 0
      }
    }
    if (ellipsis) drawn.push({text: '…', role: 'punctuation'})
    result.push(drawn)
  }
  return result
}

export {listChange}
