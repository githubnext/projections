// Text drawn under an element pinned in its scroll box (`position: sticky`), which a still image can't scroll past.
import {coveredQuoted, coveredReported} from '../constants.js'
import {describe, visible, visuallyHidden} from './paint.js'

/** Whether an element paints over what lies behind it: a background colour that isn't transparent, or an image. */
function paints(style: CSSStyleDeclaration): boolean {
  const color = style.backgroundColor
  const transparent = color === 'transparent' || /rgba\([^)]*,\s*0\)$/u.test(color) || color.endsWith(' / 0)')
  return !transparent || style.backgroundImage !== 'none'
}

/** How much two boxes overlap on each axis, CSS px. */
const overlap = (a: DOMRect, b: DOMRect): [number, number] => [
  Math.min(a.right, b.right) - Math.max(a.left, b.left),
  Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top),
]

/** Whether an element or one of its ancestors (up to `root`) is visually hidden (`sr-only`): its text isn't drawn. */
function hiddenText(element: Element, root: Element): boolean {
  for (let node: Element | null = element; node && node !== root.parentElement; node = node.parentElement) {
    if (visuallyHidden(node, getComputedStyle(node))) return true
  }
  return false
}

/**
 * The part of a line of text that is drawn: the line cut to each ancestor that clips what overflows it (an ellipsis'
 * box hides the rest of its line), or `undefined` when none of it is.
 */
function drawnPart(line: DOMRect, element: Element): DOMRect | undefined {
  let [left, top, right, bottom] = [line.left, line.top, line.right, line.bottom]
  for (let node: Element | null = element; node; node = node.parentElement) {
    const style = getComputedStyle(node)
    if (style.overflowX === 'visible' && style.overflowY === 'visible') continue
    const box = node.getBoundingClientRect()
    if (style.overflowX !== 'visible') [left, right] = [Math.max(left, box.left), Math.min(right, box.right)]
    if (style.overflowY !== 'visible') [top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)]
  }
  return right > left && bottom > top ? new DOMRect(left, top, right - left, bottom - top) : undefined
}

/**
 * Text an element pinned in its scroll box (`position: sticky`, painting a background) is drawn over, at the scroll
 * positions the page rests at: a data table's Change column pinned to its frame's right edge over the end of a cell
 * the table had no room for. Interactively the box scrolls it into view; a still image of the page hides it. Each is
 * the pinned element and the start of the text it covers. Only text that is drawn counts: each line cut to the
 * ancestors that clip it (`drawnPart`, an ellipsis hides the rest), and none that is visually hidden. Where the overlap
 * is on screen, the element drawn there is asked (`elementFromPoint`), so a line drawn above the pinned element isn't
 * counted.
 */
export function coveredText(root: Element = document.body): string[] {
  const pinned = [...root.querySelectorAll('*')].filter((element): element is HTMLElement => {
    if (!(element instanceof HTMLElement) || !visible(element)) return false
    const style = getComputedStyle(element)
    return style.position === 'sticky' && paints(style)
  })
  if (!pinned.length) return []
  const boxes = pinned.map(element => ({element, box: element.getBoundingClientRect()}))
  const found: string[] = []
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node && found.length < coveredReported; node = walker.nextNode()) {
    const text = node.textContent?.trim()
    const parent = node.parentElement
    if (!text || !parent || !visible(parent) || hiddenText(parent, root)) continue
    const range = document.createRange()
    range.selectNodeContents(node)
    const lines: DOMRect[] = []
    for (const line of range.getClientRects()) {
      const part = line.width > 0 && line.height > 0 ? drawnPart(line, parent) : undefined
      if (part) lines.push(part)
    }
    for (const {element, box} of boxes) {
      if (element.contains(node)) continue
      const hidden = lines.some(line => {
        const [x, y] = overlap(line, box)
        if (x <= 1 || y <= line.height / 2) return false
        const at = [Math.max(line.left, box.left) + x / 2, Math.max(line.top, box.top) + y / 2] as const
        const onScreen = at[0] >= 0 && at[1] >= 0 && at[0] < innerWidth && at[1] < innerHeight
        return !onScreen || element.contains(document.elementFromPoint(...at))
      })
      if (!hidden) continue
      found.push(`${describe(element)} is pinned over the text "${text.slice(0, coveredQuoted)}", which a still image can't scroll to`)
      break
    }
  }
  return found
}
