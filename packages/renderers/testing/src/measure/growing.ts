// Growing marks (a chip's sign as it grows in): what moves when every one of them is drawn at its widest.
import {describe} from './paint.js'
import {growingReported, growingTolerance} from '../constants.js'

/** What a growing mark declares: `data-projections-grows`, its growth in `--projections-grow` (1 is its widest). */
export const growingSelector = '[data-projections-grows]'

/**
 * What a growing mark moves: the layout as drawn is compared with the same layout with every growing mark
 * (`data-projections-grows`) at its widest (`--projections-grow: 1`), in one synchronous layout. A growing mark may
 * change its width and slide what shares its line, but every element around it (each row, line and card holding it)
 * keeps its box, and no element anywhere moves up or down or changes height. A mark's own parts, and a box around the
 * mark alone, are its own to change along its line. Returns a sentence for each element that moved, the first `limit` of them.
 */
export function growingShifts(root: Element = document.body, limit = growingReported): string[] {
  const marks = [...root.querySelectorAll(growingSelector)]
  if (!marks.length) return []
  const holders = new Set<Element>()
  for (const mark of marks) {
    // A box around the mark alone (a list item, a fade) grows with it; what holds anything more keeps its size.
    let node = mark.parentElement
    while (node && node !== root && node.children.length === 1) node = node.parentElement
    for (; node && node !== root.parentElement; node = node.parentElement) holders.add(node)
  }
  const elements = [...root.querySelectorAll('*')].filter(element => !marks.some(mark => mark !== element && mark.contains(element)))
  const read = () => elements.map(element => element.getBoundingClientRect())
  const drawn = read()
  const widest = document.createElement('style')
  widest.textContent = `${growingSelector} { --projections-grow: 1 !important; }`
  document.head.append(widest)
  const grown = read()
  widest.remove()
  const failures: string[] = []
  const box = (rect: DOMRect) => `[${[rect.left, rect.top, rect.width, rect.height].map(value => Math.round(value * 2) / 2).join(', ')}]`
  for (const [index, element] of elements.entries()) {
    const now = drawn[index],
      wide = grown[index]
    if (!now || !wide) continue
    const vertical = Math.abs(now.top - wide.top) > growingTolerance || Math.abs(now.height - wide.height) > growingTolerance
    const horizontal = Math.abs(now.left - wide.left) > growingTolerance || Math.abs(now.width - wide.width) > growingTolerance
    if (holders.has(element) ? !vertical && !horizontal : !vertical) continue
    failures.push(
      holders.has(element)
        ? `${describe(element)}, which holds a growing mark, is at ${box(now)} but ${box(wide)} with every mark at its widest: it must keep the size of its widest state.`
        : `${describe(element)} is at ${box(now)} but ${box(wide)} with every growing mark at its widest: a growing mark moves only what shares its line, along it.`,
    )
    if (failures.length >= limit) break
  }
  return failures
}
