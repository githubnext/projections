// `Chips`, a wrapping list of chips that keeps room for their status tabs and the layout of its widest state while their
// signs grow.
import {Children, isValidElement, useLayoutEffect, useRef, useState, type ReactNode} from 'react'
import {ChipsContext} from './chips-context.js'

/** A chip whose sign grows. */
const growing = '.pk-chip[data-projections-grows]'

/** Where each line of a chip list ends with every sign whole, and how wide it is then, measured for one layout. */
interface Lines {
  key: string
  ends: number[]
  widths: number[]
}

/**
 * The lines of a chip list as they wrap with every growing sign whole (`data-pk-widest`), in one synchronous layout:
 * the index of each line's last chip and the line's width.
 */
function measureLines(list: HTMLElement): Omit<Lines, 'key'> {
  list.setAttribute('data-pk-widest', '')
  const left = list.getBoundingClientRect().left + list.clientLeft
  const range = document.createRange()
  const boxes = [...list.children]
    .filter(item => item.classList.contains('pk-chip-item'))
    .map(item => {
      range.selectNodeContents(item)
      return range.getBoundingClientRect()
    })
  list.removeAttribute('data-pk-widest')
  const ends: number[] = [],
    widths: number[] = []
  let top = Number.NaN
  for (const [index, box] of boxes.entries()) {
    if (!(box.top <= top + 1)) {
      if (index) ends.push(index - 1)
      widths.push(0)
      top = box.top
    }
    widths.push(Math.max(widths.pop() ?? 0, box.right - left))
  }
  if (boxes.length) ends.push(boxes.length - 1)
  return {ends, widths}
}

/**
 * Chips in a wrapping list, each a list item. `tabs` keeps a status tab's room under every line, so nothing moves
 * when a chip's status appears.
 *
 * A list whose chips grow their signs (`ChipProps.sign` as a number) keeps the layout of its widest state, measured
 * once for each width and set of chips: it wraps where it would with every sign whole, each line ends in the room its
 * signs haven't taken yet, and the list is as wide and tall throughout, so a growing chip slides its neighbours along
 * its line and moves nothing else.
 */
export function Chips({
  children,
  label,
  tabs = false,
  className,
}: {
  children: ReactNode
  /** The list's accessible name. */
  label: string
  tabs?: boolean | undefined
  className?: string | undefined
}) {
  const items = Children.toArray(children)
  // What the measured lines hold: a new set of chips (or new text in them) is measured again; growth isn't.
  const held = items.map((item, index) => (isValidElement(item) ? String(item.key) : `${index}`)).join('\n')
  const list = useRef<HTMLUListElement>(null)
  const [lines, setLines] = useState<Lines | null>(null)
  const measure = useRef<(() => void) | null>(null)
  useLayoutEffect(() => {
    const element = list.current
    if (!element) return
    const holds = () => (element.querySelector(growing) ? `${held}\n${element.textContent}` : null)
    measure.current = () => {
      // Only a list whose chips grow keeps its widest layout; any other wraps as it always has.
      const key = holds()
      const measured = key === null ? null : {key, ...measureLines(element)}
      const same = (a: Lines, b: Lines) =>
        a.key === b.key && a.ends.join(',') === b.ends.join(',') && a.widths.join(',') === b.widths.join(',')
      setLines(last => (last && measured && same(last, measured) ? last : measured))
    }
    if ((lines?.key ?? null) !== holds()) measure.current()
    // Each line ends in the room its signs haven't taken yet, read from the chips as drawn now, before they paint.
    const chips = [...element.children].filter(child => child.classList.contains('pk-chip-item'))
    const ends = [...element.querySelectorAll<HTMLElement>(':scope > .pk-chips-end')]
    let start = 0
    for (const [line, end] of (lines?.ends ?? []).entries()) {
      const marks = chips.slice(start, end + 1).flatMap(chip => [...chip.querySelectorAll<HTMLElement>(growing)])
      // In 64ths of a whole sign, as each chip's growth is, so the line keeps exactly the room its signs leave.
      const left = marks.reduce(
        (sum, mark) => sum + 64 - Math.round(64 * (Number.parseFloat(mark.style.getPropertyValue('--projections-grow')) || 0)),
        0,
      )
      ends[line]?.style.setProperty('--pk-chips-room', String(left))
      start = end + 1
    }
  })
  useLayoutEffect(() => {
    const element = list.current
    if (!element) return undefined
    // A new width wraps it anew; its own size never changes while its signs grow.
    const observer = new ResizeObserver(() => measure.current?.())
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  const content: ReactNode[] = []
  for (const [index, item] of items.entries()) {
    content.push(
      <li key={isValidElement(item) && item.key !== null ? item.key : index} className="pk-chip-item">
        {item}
      </li>,
    )
    const line = lines?.ends.indexOf(index) ?? -1
    if (!lines || line < 0) continue
    // The line's end: the room its signs haven't taken yet, and, but for the last line, a break where it wraps.
    const width = line === lines.ends.length - 1 ? undefined : lines.widths[line]
    // Its room is the signs' that haven't grown (`--projections-grow: 0`): none with every sign whole.
    const style: Record<string, string> = {'--projections-grow': '0', ...(width === undefined ? {} : {'--pk-chips-line': `${width}px`})}
    content.push(<li key={`pk-chips-end-${index}`} className="pk-chips-end" aria-hidden="true" data-projections-grows="" style={style} />)
  }
  return (
    <ul ref={list} className={['pk-chips', className].filter(Boolean).join(' ')} aria-label={label} {...(tabs ? {'data-tabs': ''} : {})}>
      <ChipsContext value>{content}</ChipsContext>
    </ul>
  )
}
