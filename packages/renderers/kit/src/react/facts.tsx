// Quiet text for a card's facts: a key-value list with human labels (`Facts`, `Fact`), and a list of values whose items
// arrive, leave or change, marked inline in their change's hue rather than each drawn as a pill (`ValueList`).
import {use, type ReactNode} from 'react'
import {paneChange, statusLabels, type ChangeClassification} from '../emphasis.js'
import {ValueChange, ValueText} from './diff-components.js'
import {Chip} from './chip.js'
import {Chips} from './chips.js'
import {breakable} from './breakable.js'
import {separatorInside, ValueSeparator} from './value-separator.js'
import {useDiffEmphasis, useHeldPane, useSelectable} from './shell/frame.js'
import type {TextFont} from './type.js'
import {codeValue, ValueFontContext} from './value-font.js'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'

const signs: Partial<Record<ChangeClassification, string>> = {added: '+', removed: '−', modified: '~', renamed: '~'}

/** The element a change is set in outside a held pane: struck through (`del`) when it leaves, `ins` when it arrives. */
const markTags: Partial<Record<ChangeClassification, 'del' | 'ins'>> = {removed: 'del', added: 'ins'}

const hasContent = (value: ReactNode) => value !== undefined && value !== null && value !== false && value !== ''

const emphasisStyle = (emphasis: number | undefined) =>
  emphasis === undefined ? undefined : ({'--emphasis': emphasis} as Record<string, number>)

/**
 * A key-value list: each row a label in the UI font, muted, and its value, the labels in one column so every value
 * starts at the same place. Use it for an item's facts and settings, rather than pills; `labelFont="code"` is for
 * labels that are data keys (`Fields` is that). `valueFont="code"` sets every value as code (paths, versions,
 * expressions), and a row's own `font` sets one.
 */
export function Facts({
  children,
  labelFont = 'text',
  valueFont = 'text',
  label,
  className,
}: {
  children: ReactNode
  /** `text` (the default) for human labels ("Runs on"); `code` for data keys (`timeoutMinutes`), in monospace. */
  labelFont?: TextFont
  /** `text` (the default) for values in words; `code` for values that are code (`ubuntu-latest`, `>= 18`), in monospace. */
  valueFont?: TextFont
  /** The list's accessible name, when its context doesn't give one. */
  label?: string
  className?: string
}) {
  return (
    <dl className={className ? `pk-facts ${className}` : 'pk-facts'} data-label-font={labelFont} aria-label={label}>
      <ValueFontContext value={valueFont}>{children}</ValueFontContext>
    </dl>
  )
}

/**
 * One row of `Facts`: its label, its value and, optionally, a muted note after the value (`meta`: "and 8 run steps"),
 * so a count or a note sits beside a label rather than alone on a line. A row that arrives or leaves as a whole takes
 * `change`: its label is marked in the change's hue, struck through when it leaves, and said in words. In a held pane
 * it is marked only on its side (`paneShows`), and never struck through. `font` sets the value's font (by default the
 * list's `valueFont`); the note stays in the UI font.
 */
export function Fact({
  label,
  children,
  meta,
  font,
  change = 'unchanged',
  emphasis,
}: {
  label: ReactNode
  children?: ReactNode
  meta?: ReactNode
  /** `code` for a value that is code (a path, a version, an expression), in monospace; left out, the list's `valueFont`. */
  font?: TextFont
  change?: ChangeClassification
  /** How strongly `change` shows, 0 to 1; left out, the row follows the `--emphasis` of the item around it. */
  emphasis?: number
}) {
  const listFont = use(ValueFontContext)
  const value = (font ?? listFont) === 'code' && hasContent(children) ? codeValue(children) : children
  const pane = useHeldPane()
  const shown = paneChange(change, pane)
  const changed = shown !== 'unchanged'
  // A held pane shows one revision: its changes in their hue, never struck through (`del`) or underlined (`ins`).
  const Label = markTags[pane ? 'unchanged' : shown] ?? 'span'
  return (
    <div className="pk-fact" style={emphasisStyle(emphasis)}>
      <dt className="pk-type-label">
        {changed ? (
          <Label className="pk-value-mark" data-change={shown}>
            <span className="sr-only">{statusLabels[shown]}: </span>
            {label}
          </Label>
        ) : (
          label
        )}
      </dt>
      <dd>
        {changed ? (
          <Label className="pk-value-mark" data-change={shown}>
            {value}
          </Label>
        ) : (
          value
        )}
        {meta !== undefined && meta !== null && meta !== false && (
          <span className="pk-fact-meta" data-alone={hasContent(children) ? undefined : ''}>
            {meta}
          </span>
        )}
      </dd>
    </div>
  )
}

/** One item of a `ValueList`. */
export interface ValueItem {
  /** React key: unique within the list and stable across renders. */
  key: string
  /** What the item says: its value now (or, removed, its last value). */
  label: ReactNode
  /** The item's own change. Unchanged (the default) draws it plain. */
  change?: ChangeClassification | undefined
  /** A modified item's previous value: drawn struck through before `label`, with an arrow (`ValueChange variant="text"`). */
  was?: ReactNode
  /** Makes the item a selectable part (`data-entity-id`), with the list's `onSelect`. */
  entityId?: string | undefined
}

/**
 * A list of values whose items may arrive, leave or change, as text: comma-separated on a line by default, or one per
 * line (`layout="stack"`). An arrived item is in the added hue after a `+`, a removed one struck through in the removed
 * hue after a `−`, and a modified one its old value struck through, an arrow, then its new one; each fades with
 * `emphasis` (left out, the `--emphasis` of the item around it) and is said in words. A held pane shows each item as
 * its side has it (a modified item's old value in Before, its new one in After), marks only its side's changes
 * (`paneShows`) in their hue, and draws no signs and nothing struck through. No item is boxed: for a few
 * items a reader picks out or selects, such as tools or services, `display="chips"` draws them as chips instead
 * (`ChangePills`), keeping each item's change, sign, previous value and font. `font="code"` sets every item as code.
 */
export function ValueList({
  items,
  label,
  layout = 'inline',
  separator = 'comma',
  font,
  code: codeProp = false,
  sign = true,
  display = 'text',
  emphasis,
  onSelect,
  selectedId,
  className,
}: {
  items: readonly ValueItem[]
  /** The list's accessible name. */
  label: string
  /** `inline` (the default): items on a line that wraps between them; `stack`: one per line. */
  layout?: 'inline' | 'stack'
  /** Between inline items: `comma` (the default), `dot` (a middle dot, for short tokens) or `none`. */
  separator?: 'comma' | 'dot' | 'none'
  /** `text` (the default) for items in words; `code` for items that are code (identifiers, versions, paths), in monospace. */
  font?: TextFont
  /** The older spelling of `font="code"`, kept for renderers written before `font`. */
  code?: boolean
  /** Puts each changed item's sign (`+`, `−`, `~`) before it, as a diff does (the default). */
  sign?: boolean
  /** `text` (the default), or `chips` for a few items a reader picks out or selects. */
  display?: 'text' | 'chips'
  /**
   * How strongly changes show, 0 to 1; left out, the host's emphasis in diff mode (so an unchanged card's changed items
   * are still marked, the card itself neutral), else the `--emphasis` of the item around it.
   */
  emphasis?: number
  onSelect?: ((id: string) => void) | undefined
  selectedId?: string | null | undefined
  className?: string
}) {
  const code = (font ?? (codeProp ? 'code' : 'text')) === 'code'
  // Where nothing can be selected, the items are text, not buttons (a chip sees to its own).
  const selectable = useSelectable()
  const pane = useHeldPane()
  // A held pane shows each item as its side has it: a modified item's old value in Before, its new one in After.
  const own = (item: ValueItem) => (pane === 'before' && item.change === 'modified' && item.was !== undefined ? item.was : item.label)
  // In the diff, each item marks its own change at the host's emphasis, even in an unchanged card (whose emphasis is 0).
  const diffEmphasis = useDiffEmphasis()
  const strength = emphasis ?? diffEmphasis
  if (display === 'chips') {
    // Chips wrap in a row, so `layout` and `separator` don't apply; everything else does.
    return (
      <Chips label={label} {...(className !== undefined ? {className} : {})}>
        {items.map(item => {
          const change = item.change ?? 'unchanged'
          const id = item.entityId
          return (
            <Chip
              key={item.key}
              label={
                change === 'modified' && item.was !== undefined && !pane ? (
                  <ValueChange layout="inline" font={code ? 'code' : 'text'} before={item.was} after={item.label} />
                ) : (
                  own(item)
                )
              }
              font={code ? 'code' : 'text'}
              change={change}
              sign={sign}
              {...(strength !== undefined ? {emphasis: strength} : {})}
              {...(id !== undefined && onSelect ? {id, onSelect, selected: selectedId === id} : {})}
            />
          )
        })}
      </Chips>
    )
  }
  // An item wraps only between its words and separators (`BreakableText`), never inside a word.
  const text = (content: ReactNode, suffix?: ReactNode) =>
    code ? <span {...identifierAttributes}>{breakable(content, suffix)}</span> : breakable(content, suffix)
  return (
    <ul
      className={className ? `pk-value-list ${className}` : 'pk-value-list'}
      data-layout={layout}
      data-separator={layout === 'inline' ? separator : undefined}
      aria-label={label}
      style={emphasisStyle(strength)}
    >
      {items.map((item, index) => {
        const change = paneChange(item.change ?? 'unchanged', pane)
        const id = item.entityId
        const separated = <ValueSeparator layout={layout} separator={separator} last={index === items.length - 1} />
        const inline = separatorInside(change, own(item), Boolean(id !== undefined && onSelect && selectable))
        const value =
          change === 'modified' && item.was !== undefined && !pane ? (
            // Said in words, as a marked item is: the status, then what it was and is.
            <>
              <span className="sr-only">{statusLabels.modified}: </span>
              <ValueText before={text(item.was)} after={text(item.label)} />
            </>
          ) : change === 'unchanged' ? (
            text(own(item), inline ? separated : undefined)
          ) : (
            <ValueMark change={change} sign={sign}>
              {text(own(item))}
            </ValueMark>
          )
        return (
          <li key={item.key} className="pk-value-item">
            {id !== undefined && onSelect && selectable ? (
              <button
                type="button"
                className={id === selectedId ? 'pk-value-select pk-part selected' : 'pk-value-select pk-part'}
                data-entity-id={id}
                aria-pressed={id === selectedId}
                onClick={event => {
                  event.stopPropagation()
                  onSelect(id)
                }}
              >
                {value}
              </button>
            ) : id !== undefined && onSelect ? (
              // Not selectable here, still the item the host's filter and annotations find.
              <span data-entity-id={id}>{value}</span>
            ) : (
              <span className="pk-value-text">{value}</span>
            )}
            {!inline && separated}
          </li>
        )
      })}
    </ul>
  )
}

/**
 * One value marked with its own change, inline, as `ValueList` marks its items: its change's hue on the text, its sign
 * before it (`sign`), struck through when it leaves, said in words, fading with `emphasis` (or the item's around it).
 * Unchanged, it is the value alone. In a held pane it is marked only on its side (`paneShows`), in its hue alone: no
 * sign and nothing struck through, whatever `sign` says.
 */
export function ValueMark({
  change = 'unchanged',
  sign = true,
  emphasis,
  children,
}: {
  change?: ChangeClassification
  sign?: boolean
  emphasis?: number
  children: ReactNode
}) {
  const pane = useHeldPane()
  const shown = paneChange(change, pane)
  if (shown === 'unchanged') return <>{children}</>
  // A held pane shows one revision: its changes in their hue, never struck through (`del`) or underlined (`ins`).
  const Tag = markTags[pane ? 'unchanged' : shown] ?? 'span'
  return (
    <Tag className="pk-value-mark" data-change={shown} style={emphasisStyle(emphasis)}>
      <span className="sr-only">{statusLabels[shown]}: </span>
      {sign && !pane && signs[shown] && (
        <span className="pk-value-sign" aria-hidden="true">
          {signs[shown]}
        </span>
      )}
      {children}
    </Tag>
  )
}
