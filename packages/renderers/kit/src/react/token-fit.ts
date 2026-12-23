// The token rule in HTML (`BreakableText`'s `pk-token`): a token of several segments is an inline block, so a line
// breaks between tokens where one fits, and the token moves to the next line whole, while the text's narrowest width
// (a table column's, a flex item's) is still its longest segment's. A token longer than a line wraps inside that block,
// which then fills its line and holds its lines apart from the text's: so it is marked (`data-pk-long`) and drawn
// inline instead, breaking at its own break opportunities with the text around it. What follows it shares its last
// line, and its further lines start where any further line of its text does (a signature's hanging indent).
import type {RefObject} from 'react'
import {layoutFit} from './layout-fit.js'

/** Where a token longer than its line is marked, so the stylesheet lets it break inside. */
export const longTokenAttribute = 'data-pk-long'

/**
 * Whether a token drawn as a block of its own wraps inside it: some of its text is drawn below the middle of its first
 * line (a run in another font on the same line sits a little higher or lower, never that far).
 */
function wraps(token: HTMLElement): boolean {
  const range = token.ownerDocument.createRange()
  range.selectNodeContents(token)
  const drawn = [...range.getClientRects()].filter(box => box.width > 0)
  const [first] = drawn
  return first !== undefined && drawn.some(box => box.top > first.top + first.height / 2)
}

/**
 * Marks every registered token longer than its line and unmarks the rest. Each is read as a block of its own, all at
 * once, and then marked: whether a token wraps never depends on another's being marked, since one that fits its line
 * is moved to a line of its own where it doesn't follow the text before it. A token may hold a long segment broken at
 * its punctuation (`pk-run`), itself a token: both are read, and a run longer than its line marks the token holding it long too.
 */
const useTokenLayout = layoutFit(texts => {
  const tokens = texts.flatMap(text => [...text.querySelectorAll<HTMLElement>('.pk-token')])
  for (const token of tokens) token.removeAttribute(longTokenAttribute)
  const long = tokens.filter(wraps)
  for (const token of long) token.setAttribute(longTokenAttribute, '')
})

/**
 * A ref for a breakable text's element when it holds tokens (`active`): its tokens longer than their line are marked
 * (`longTokenAttribute`) before paint whenever it is drawn, and again when the box its lines are in changes width or a
 * font arrives. Until measured (a page drawn without layout) every token is a block of its own.
 */
export function useTokenFit(active: boolean): RefObject<HTMLSpanElement | null> {
  return useTokenLayout(active)
}
