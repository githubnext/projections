// `Chips`, a wrapping list of chips that keeps room for their status tabs and the layout of its widest state while their
// signs grow.
import {Children, isValidElement, useLayoutEffect, useRef, useState, type ReactNode} from 'react'
import {ChipsContext} from './chips-context.js'

/** A chip whose sign grows. */
const growing = '.pk-chip[data-projections-grows]'

/** Where each line of a chip list ends with every sign whole, measured for one width and set of chips. */
interface Lines {
  key: string
  /** The index of each line's last chip. */
  ends: number[]
}

/** The chips of a list, in order (not those of a list inside one). */
const itemsOf = (list: HTMLElement) =>
  [...list.querySelectorAll<HTMLElement>('.pk-chip-item')].filter(item => item.closest('.pk-chips') === list)

/**
 * Where a chip list's lines end as it wraps with every growing sign whole (`data-pk-widest` draws it so, its lines one
 * wrapping row again), in one synchronous layout.
 */
function measureLines(list: HTMLElement): number[] {
  list.setAttribute('data-pk-widest', '')
  const range = document.createRange()
  const tops = itemsOf(list).map(item => {
    range.selectNodeContents(item)
    return range.getBoundingClientRect().top
  })
  list.removeAttribute('data-pk-widest')
  const ends = tops.flatMap((top, index) => (index && !(top <= (tops[index - 1] ?? top) + 1) ? [index - 1] : []))
  return tops.length ? [...ends, tops.length - 1] : []
}

/**
 * Chips in a wrapping list, each a list item. `tabs` keeps a status tab's room under every line, so nothing moves
 * when a chip's status appears.
 *
 * A list whose chips grow their signs (`ChipProps.sign` as a number) keeps the layout of its widest state, measured
 * once for each width and set of chips: its lines break where they would with every sign whole, each line ends in the
 * room its signs haven't taken yet, and the list is as wide and tall throughout, so a growing chip slides its
 * neighbours along its line and moves nothing else.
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
      const measured = key === null ? null : {key, ends: measureLines(element)}
      const same = (last: Lines | null) => last?.key === measured?.key && last?.ends.join(',') === measured?.ends.join(',')
      setLines(last => (last && same(last) ? last : measured))
    }
    if ((lines?.key ?? null) !== holds()) measure.current()
    // Each line ends in the room its signs haven't taken yet, read from the chips as drawn now, before they paint.
    for (const line of element.querySelectorAll<HTMLElement>(':scope > .pk-chips-line')) {
      const marks = [...line.querySelectorAll<HTMLElement>(growing)].filter(mark => mark.closest('.pk-chips') === element)
      // In 64ths of a whole sign, as each chip's growth is, so the line keeps exactly the room its signs leave.
      const left = marks.reduce(
        (sum, mark) => sum + 64 - Math.round(64 * (Number.parseFloat(mark.style.getPropertyValue('--projections-grow')) || 0)),
        0,
      )
      line.querySelector<HTMLElement>(':scope > ul > .pk-chips-end')?.style.setProperty('--pk-chips-room', String(left))
    }
  })
  useLayoutEffect(() => {
    const element = list.current
    if (!element) return undefined
    // A new width, or a font that loads after the first frame, wraps it anew; its own size never changes while its
    // signs grow.
    const update = () => measure.current?.()
    const observer = new ResizeObserver(update)
    observer.observe(element)
    const fonts = element.ownerDocument.fonts as FontFaceSet | undefined
    fonts?.addEventListener('loadingdone', update)
    return () => {
      observer.disconnect()
      fonts?.removeEventListener('loadingdone', update)
    }
  }, [])
  const item = (child: ReactNode, index: number) => (
    <li key={isValidElement(child) && child.key !== null ? child.key : index} className="pk-chip-item">
      {child}
    </li>
  )
  // Measured, each line is a row of its own that never wraps, ending in the room its signs haven't taken yet
  // (`--projections-grow: 0`: none with every sign whole).
  const content = lines
    ? lines.ends.map((end, line) => (
        <li key={`pk-chips-line-${end}`} className="pk-chips-line" role="none">
          <ul className="pk-chips-row" role="none">
            {items
              .slice((lines.ends[line - 1] ?? -1) + 1, end + 1)
              .map((child, index) => item(child, (lines.ends[line - 1] ?? -1) + 1 + index))}
            <li
              className="pk-chips-end"
              aria-hidden="true"
              data-projections-grows=""
              style={{'--projections-grow': 0} as Record<string, number>}
            />
          </ul>
        </li>
      ))
    : items.map(item)
  return (
    <ul
      ref={list}
      className={['pk-chips', className].filter(Boolean).join(' ')}
      aria-label={label}
      {...(tabs ? {'data-tabs': ''} : {})}
      {...(lines ? {'data-pk-lines': ''} : {})}
    >
      <ChipsContext value>{content}</ChipsContext>
    </ul>
  )
}
