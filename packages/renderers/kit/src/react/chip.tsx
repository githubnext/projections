// A chip: one small item as a pill (a category dot, a label, trailing content), its change painted, signed or said in a
// status tab under it, and `Chips`, a wrapping list of them that keeps room for those tabs.
import {Children, createContext, isValidElement, use, useLayoutEffect, useRef, useState, type ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {classifyChange, describeChange, statusLabels, type ChangeClassification} from '../emphasis.js'
import type {StatusChange} from '../svg-status.js'
import {toneAttributes, type Tone} from '../tone.js'
import {StatusTab} from './status-tab.js'
import {useSelectable} from './shell/frame.js'

const signs: Partial<Record<ChangeClassification, string>> = {added: '+', removed: '−', modified: '~', renamed: '~'}

/** Whether a chip is in a `Chips` list, whose lines keep a growing chip's room instead of the chip itself. */
const ChipsContext = createContext(false)

/** A chip whose sign grows. */
const growing = '.pk-chip[data-projections-grows]'

/** Props of `Chip`. */
export interface ChipProps {
  /** What the chip names. */
  label: ReactNode
  /** `code` (the default) sets the label in the monospace font as an identifier; `text` keeps the UI font. */
  font?: 'code' | 'text' | undefined
  /** The chip's own change. Unchanged (the default) draws it plain. */
  change?: ChangeClassification | undefined
  /**
   * Paints the change: the chip's edge and fill in its hue (the default). Turn it off for a chip that arrives or
   * leaves with an item already marked around it, so change colors never nest; its sign and words still say it.
   */
  paint?: boolean | undefined
  /**
   * Puts the change's sign (`+`, `−`, `~`) before the label, as a diff does. `true` draws it whole, for a static
   * comparison. A number from 0 to 1 grows it in place on the progress clock: pass `props.sign(row)` (`stepSigns`), 0
   * at both endpoints, where the chip is drawn exactly as an unchanged one, with no sign and no room for it. A growing
   * chip changes width; the lines, rows and cards around it keep the size of its widest state (see `Chips`).
   */
  sign?: boolean | number | undefined
  /**
   * How strongly the change is shown (`RendererProps.emphasis`), 0 to 1: the hue and the status tab fade with it. Left
   * out, the chip follows the `--emphasis` of the item around it (fully shown when there is none).
   */
  emphasis?: number | undefined
  /**
   * A status tab hanging under the chip (`StatusTab`), for its change in words; keep its room with `<Chips tabs>`. The
   * chip reserves the tab's width from `status`, so the chip's width doesn't change as the tab fades in or out. Pass
   * `status` to every chip in a comparison at every progress, including the endpoints: either the item's change row
   * or `{status: 'unchanged'}` (which reserves nothing and shows no tab). Passing `status` only while a change is
   * visible makes the chip narrow when the tab disappears.
   */
  status?: StatusChange | undefined
  /** A category's color (a CSS color, such as `useCategories`' `color(key)`), as a dot before the label. */
  dot?: string | undefined
  /**
   * The dot's category key, set as `data-projections-category` (as `Swatch` does) so renderer checks treat the dot as
   * a category color rather than change paint. Pass it whenever the dot's color comes from a palette ranked over both
   * revisions (`useCategories`, `categoriesOf`): the checks compare the key, not the color, which re-ranking changes.
   * When omitted, the key is the `dot` color itself, which holds only for a color fixed per category.
   */
  category?: string | undefined
  /** How much the chip asks for attention apart from its change (`Tone`). */
  tone?: Tone | undefined
  /** What follows the label: a count, a note. */
  children?: ReactNode
  /** Makes the chip a button that selects this ID (`data-entity-id`), with `onSelect`. */
  id?: string | undefined
  /** Whether the host has selected the chip's item (`RendererProps.selectedId`). */
  selected?: boolean | undefined
  /** Selects the chip's item (`RendererProps.onSelect`). */
  onSelect?: ((id: string) => void) | undefined
  /**
   * Marks the chip as a ring unit of its own (`data-projections-unit`), for a chip that is an item. By default a
   * selectable chip is a part (`pk-part`) of the unit around it.
   */
  unit?: boolean | undefined
  /** Extra words for assistive technology, after the label. */
  description?: string | undefined
  /** More classes on the chip. */
  className?: string | undefined
}

/**
 * One small item as a pill: an optional category dot, its label (monospace by default) and trailing content, in a
 * neutral edge. A changed chip is painted in its change's hue (fading with `emphasis`), struck through when removed,
 * and can carry its sign and a status tab; assistive technology hears its change in words. With `id` and `onSelect`
 * it is a button that selects the item.
 */
export function Chip({
  label,
  font = 'code',
  change = 'unchanged',
  paint = true,
  sign = false,
  emphasis,
  status,
  dot,
  category,
  tone,
  children,
  id,
  selected = false,
  onSelect,
  unit = false,
  description,
  className,
}: ChipProps) {
  const changed = change !== 'unchanged'
  // A sign that grows: its share, 0 to 1 in 64ths (see chips.css), as `--projections-grow`, which the stable-layout
  // check sets to 1.
  const signed = sign !== false && changed && signs[change] !== undefined
  const growth =
    signed && typeof sign === 'number' ? (Number.isFinite(sign) ? Math.round(64 * Math.max(0, Math.min(1, sign))) / 64 : 0) : undefined
  const listed = use(ChipsContext)
  // What assistive technology hears: the status tab's words when there is one (it is hidden from it), else the change.
  const said = status && classifyChange(status) !== 'unchanged' ? describeChange(status) : changed ? statusLabels[change] : undefined
  const painted = changed && paint
  const classes = ['pk-chip', id !== undefined && !unit && 'pk-part', selected && 'selected', className].filter(Boolean).join(' ')
  // The chip's own emphasis, else the item's around it.
  const style: Record<string, number> | undefined =
    emphasis === undefined && growth === undefined
      ? undefined
      : {...(emphasis === undefined ? {} : {'--emphasis': emphasis}), ...(growth === undefined ? {} : {'--projections-grow': growth})}
  const attributes = {
    className: classes,
    ...(painted ? {'data-change': change} : {}),
    ...(changed ? {'data-chip-change': change} : {}),
    // Outside a chip list, a growing chip keeps its widest room after it; in one, its line keeps it (`Chips`).
    ...(growth === undefined ? {} : {'data-projections-grows': '', ...(listed ? {} : {'data-chip-alone': ''})}),
    ...(id !== undefined ? {'data-entity-id': id} : {}),
    ...(unit ? {'data-projections-unit': ''} : {}),
    // Without its own emphasis, a chip's status tab fades with the item's around it, as its paint does.
    ...(status && emphasis === undefined ? {'data-chip-inherits': ''} : {}),
    style,
  }
  // Where nothing can be selected, a chip is text, not a button.
  const selectable = useSelectable()
  const content = (
    <>
      {status && (
        <span className="pk-chip-reserve" aria-hidden="true">
          <StatusTab change={status} emphasis={0} measure />
        </span>
      )}
      <span className="pk-chip-body">
        {dot !== undefined && (
          <span className="pk-chip-dot" data-projections-category={category ?? dot} style={{background: dot}} aria-hidden="true" />
        )}
        {signed && (
          <span className="pk-chip-sign pk-label" aria-hidden="true">
            {signs[change]}
          </span>
        )}
        {said && <span className="sr-only">{said}: </span>}
        <span className="pk-chip-label pk-label" {...(font === 'code' ? identifierAttributes : {})} {...toneAttributes(tone)}>
          {label}
        </span>
        {Children.toArray(children).some(child => child !== '') && <span className="pk-chip-trailing pk-label">{children}</span>}
        {description && <span className="sr-only">, {description}</span>}
      </span>
      {status && <StatusTab change={status} emphasis={emphasis ?? 1} />}
    </>
  )
  if (id !== undefined && onSelect && selectable) {
    return (
      <button
        type="button"
        {...attributes}
        aria-pressed={selected}
        onClick={event => {
          event.stopPropagation()
          onSelect(id)
        }}
      >
        {content}
      </button>
    )
  }
  return <span {...attributes}>{content}</span>
}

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
