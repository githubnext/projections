// `Chips`, a wrapping list of chips that keeps room for their status tabs and the layout of its widest state while their
// signs grow.
import {Children, isValidElement, useLayoutEffect, useRef, useState, type ReactNode} from 'react'
import {ChipsContext} from './chips-context.js'

/** A chip whose sign grows. */
const growing = '.pk-chip[data-projections-grows]'

/** Where each line of a chip list ends with every sign whole, measured for one width and set of chips. */
interface Lines {
  key: string
  /** Each line's last chip (its key) and how wide the line is, from the list's content edge. */
  ends: {key: string; width: number}[]
}

/** The chips of a list, in order (not those of a list inside one). */
const itemsOf = (list: HTMLElement) =>
  [...list.querySelectorAll<HTMLElement>('.pk-chip-item')].filter(item => item.closest('.pk-chips') === list)

/**
 * Each line of a chip list as it wraps with every growing sign whole (`data-pk-widest`, which also takes out the lines'
 * ends), in one synchronous layout: its last chip's key (of `keys`, the list's in order) and its width.
 */
function measureLines(list: HTMLElement, keys: readonly string[]): Lines['ends'] {
  list.setAttribute('data-pk-widest', '')
  const start = list.getBoundingClientRect().left + list.clientLeft + Number.parseFloat(getComputedStyle(list).paddingInlineStart)
  const range = document.createRange()
  const items = itemsOf(list).map((item, index) => {
    range.selectNodeContents(item)
    const box = range.getBoundingClientRect()
    return {key: keys[index] ?? '', top: box.top, right: box.right - start}
  })
  list.removeAttribute('data-pk-widest')
  const ends: Lines['ends'] = []
  let width = 0
  for (const [index, item] of items.entries()) {
    width = Math.max(width, item.right)
    const next = items[index + 1]
    if (next && next.top <= item.top + 1) continue
    ends.push({key: item.key, width})
    width = 0
  }
  return ends
}

/**
 * Sets each line end's room: what the growing chips before it, back to the previous end, haven't taken yet, each the
 * least of its slack (`useGrowSlack`) and what its sign has yet to grow, as a length the end's `--projections-grow`
 * (0, or 1 where a check draws every mark at its widest) scales away.
 */
function setRooms(list: HTMLElement) {
  let rooms: string[] = []
  for (const child of list.children) {
    if (!(child instanceof HTMLElement)) continue
    if (child.classList.contains('pk-chips-end')) {
      child.style.setProperty('--pk-chips-room', rooms.length ? `calc(${rooms.join(' + ')})` : '0px')
      rooms = []
      continue
    }
    for (const chip of child.querySelectorAll<HTMLElement>(growing)) {
      if (chip.closest('.pk-chips') !== list) continue
      const grow = Number.parseFloat(chip.style.getPropertyValue('--projections-grow')) || 0
      const slack = chip.style.getPropertyValue('--pk-chip-slack') || 'var(--pk-chip-sign-room)'
      rooms.push(`min(${slack}, ${1 - grow} * var(--pk-chip-sign-room))`)
    }
  }
}

/**
 * Chips in a wrapping list, each a list item. `tabs` keeps a status tab's room under every line, so nothing moves
 * when a chip's status appears.
 *
 * A list whose chips grow their signs (`ChipProps.sign` as a number) keeps the layout of its widest state, measured
 * once for each width, font and set of chips: after the last chip of each line as it wraps with every sign whole, it
 * keeps the room that line's signs haven't taken yet (`pk-chips-end`), so every line is as wide as it is then and
 * breaks in the same place. A growing chip slides its neighbours along its line and moves nothing else; the chips stay
 * where they are in the list, so one that has focus keeps it as the lines are measured again.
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
  const keyOf = (child: ReactNode, index: number) => (isValidElement(child) && child.key !== null ? child.key : `${index}`)
  // What the measured lines hold: a new set of chips (or new text in them) is measured again; growth isn't.
  const keys = items.map(keyOf)
  const held = keys.join('\n')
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
      const measured = key === null ? null : {key, ends: measureLines(element, keys)}
      const same = (last: Lines | null) => JSON.stringify(last) === JSON.stringify(measured)
      setLines(last => (last && same(last) ? last : measured))
      setRooms(element)
    }
    if ((lines?.key ?? null) !== holds()) measure.current()
    // Each line's end keeps the room its signs haven't taken yet, read from the chips as drawn now, before they paint.
    setRooms(element)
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
  const ends = new Map(lines?.ends.map(({key, width}, line) => [key, line === lines.ends.length - 1 ? undefined : width]))
  // One flat list, whatever its lines: a line's end is a sibling after its last chip, so no chip moves to a new parent.
  const content = items.flatMap((child, index) => {
    const key = keyOf(child, index)
    const item = (
      <li key={key} className="pk-chip-item">
        {child}
      </li>
    )
    if (!ends.has(key)) return [item]
    // But for the last line, the end takes the rest of the line, so nothing from the next line fits beside it.
    const width = ends.get(key)
    const end = (
      <li
        key={`pk-chips-end:${key}`}
        className="pk-chips-end"
        aria-hidden="true"
        data-projections-grows=""
        {...(width === undefined ? {} : {'data-pk-break': '', style: {'--pk-chips-line': `${width}px`} as Record<string, string>})}
      />
    )
    return [item, end]
  })
  return (
    <ul ref={list} className={['pk-chips', className].filter(Boolean).join(' ')} aria-label={label} {...(tabs ? {'data-tabs': ''} : {})}>
      <ChipsContext value>{content}</ChipsContext>
    </ul>
  )
}
