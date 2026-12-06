import type {ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {statusLabels, type ChangeClassification, type Pane} from '../emphasis.js'
import {breakable} from './breakable.js'
import {Chip} from './chip.js'
import {Chips} from './chips.js'
import {useHeldPane} from './shell/frame.js'
import type {TextFont} from './type.js'

const present = (value: ReactNode) => value !== undefined && value !== null && value !== false

/**
 * A value change as a held pane shows it: only its side's value, in its change's hue (modified when both sides have
 * one, else removed in Before or added in After), or nothing when its side has none.
 */
function paneValue(before: ReactNode, after: ReactNode, pane: Pane): {value: ReactNode; change: ChangeClassification} | undefined {
  const value = pane === 'before' ? before : after
  if (!present(value)) return undefined
  return {value, change: present(before) && present(after) ? 'modified' : pane === 'before' ? 'removed' : 'added'}
}

/**
 * A value that changed: the old one struck through in a removed pill, then
 * the new one in an added pill, stacked (the default) or on one line with an
 * arrow. Assistive technology reads "was …, now …". A missing side shows
 * only the other pill. `font="code"` marks the values as code (a type, a
 * version, a path, an expression), in the monospace font; the UI font is the
 * default, for values in words. `variant="text"` draws the same change as
 * text, with no pills: the old value struck through in the removed hue, an
 * arrow, then the new one in the added hue (always on one line); use it in
 * key-value lists and running text, where pills would be loud. A held pane shows only its side's value, in its
 * change's hue (modified when both sides have one), struck through nowhere. A text value wraps only between its words
 * (`BreakableText`).
 */
export function ValueChange({
  before,
  after,
  layout = 'stacked',
  font,
  code = false,
  variant = 'pills',
  className,
}: {
  before?: ReactNode
  after?: ReactNode
  layout?: 'stacked' | 'inline'
  /** `text` (the default) for values in words; `code` for code (a type, a version, a path), in the monospace font. */
  font?: TextFont
  /** The older spelling of `font="code"`, kept for renderers written before `font`. */
  code?: boolean
  /** `pills` (the default): each side in its own pill; `text`: plain text in the change hues. */
  variant?: 'pills' | 'text'
  className?: string
}) {
  const has = present
  const label = (font ?? (code ? 'code' : 'text')) === 'code' ? identifierAttributes : {}
  const pane = useHeldPane()
  if (pane && variant === 'pills') {
    const shown = paneValue(before, after, pane)
    if (!shown) return null
    return (
      <span className={`pk-value-change${className ? ` ${className}` : ''}`} data-layout={layout}>
        <span className="pk-change-pill" data-change={shown.change}>
          <span className="sr-only">{statusLabels[shown.change]}: </span>
          <span className="pk-label" {...label}>
            {breakable(shown.value)}
          </span>
        </span>
      </span>
    )
  }
  if (variant === 'text') {
    const text = (value: ReactNode) => (has(value) ? <span {...label}>{breakable(value)}</span> : undefined)
    return <ValueText before={text(before)} after={text(after)} {...(className !== undefined ? {className} : {})} />
  }
  return (
    <span className={`pk-value-change${className ? ` ${className}` : ''}`} data-layout={layout}>
      {has(before) && (
        <del className="pk-change-pill" data-change="removed">
          <span className="sr-only">was </span>
          <span className="pk-label" {...label}>
            {breakable(before)}
          </span>
        </del>
      )}
      {has(before) && has(after) && layout === 'inline' && (
        // Trimmed to its capitals as the pills' values are, so on a row's surface it centres as they do.
        <span className="pk-value-arrow pk-label" aria-hidden="true">
          →
        </span>
      )}
      {has(after) && (
        <ins className="pk-change-pill" data-change="added">
          <span className="sr-only">{has(before) ? ', now ' : 'now '}</span>
          <span className="pk-label" {...label}>
            {breakable(after)}
          </span>
        </ins>
      )}
    </span>
  )
}

/** One pill of a `ChangePills` list. */
export interface PillItem {
  /** React key for the pill: unique within the list and stable across renders. */
  key: string
  /** The pill's content. */
  label: ReactNode
  /** Changed pills carry a sign (+, − or ~) and their hue; unchanged ones are plain. */
  change?: 'added' | 'removed' | 'modified' | 'unchanged'
  /** Makes the pill a selectable part (`data-entity-id`), activated with `onSelect`. */
  entityId?: string
}

/**
 * A list whose items arrive, leave or change, as chips (`Chip`): added ones with `+` in the added hue, removed ones
 * with `−` struck through in the removed hue, modified ones with `~` in the modified hue, and unchanged ones plain, for
 * context. Each says its change to assistive technology. Pills with an `entityId` are buttons that select it.
 */
export function ChangePills({
  items,
  label,
  onSelect,
  selectedId,
  className,
}: {
  items: readonly PillItem[]
  /** The list's accessible name. */
  label: string
  onSelect?: ((id: string) => void) | undefined
  selectedId?: string | null | undefined
  className?: string
}) {
  return (
    <Chips label={label} className={className}>
      {items.map(item => (
        <Chip
          key={item.key}
          label={item.label}
          font="text"
          change={item.change ?? 'unchanged'}
          sign
          {...(item.entityId !== undefined && onSelect ? {id: item.entityId, onSelect, selected: selectedId === item.entityId} : {})}
        />
      ))}
    </Chips>
  )
}

/**
 * `ValueChange` inside SVG: one text line at `x`, `y` (the baseline) with
 * the old value struck through in the removed hue, an arrow, then the new
 * value in the added hue. Pass identifier attributes (the SDK's
 * `identifier`) for code values such as versions. A held pane draws only its
 * side's value, in the modified hue.
 */
export function SvgValueChange({
  before,
  after,
  x,
  y,
  anchor = 'start',
  className,
  ...rest
}: {
  before: string
  after: string
  x: number
  y: number
  anchor?: 'start' | 'middle' | 'end'
  className?: string
} & Record<`data-${string}`, string>) {
  const pane = useHeldPane()
  if (pane) {
    return (
      <text x={x} y={y} textAnchor={anchor} className={`pk-svg-value-change${className ? ` ${className}` : ''}`} {...rest}>
        <tspan className="pk-svg-own" data-change-hue="modified">
          {pane === 'before' ? before : after}
        </tspan>
      </text>
    )
  }
  return (
    <text x={x} y={y} textAnchor={anchor} className={`pk-svg-value-change${className ? ` ${className}` : ''}`} {...rest}>
      <tspan className="pk-svg-was">{before}</tspan>
      <tspan className="pk-svg-arrow"> → </tspan>
      <tspan className="pk-svg-now">{after}</tspan>
    </text>
  )
}

/**
 * A value that changed in place, as text: the old one struck through in the removed hue, an arrow, then the new one
 * in the added hue, with no pills. `ValueChange variant="text"` is this. A held pane shows only its side's value, in
 * its change's hue (modified when both sides have one), struck through nowhere. A text value wraps only between its
 * words (`BreakableText`).
 */
export function ValueText({before, after, className}: {before?: ReactNode; after?: ReactNode; className?: string}) {
  const has = present
  const pane = useHeldPane()
  if (pane) {
    const shown = paneValue(before, after, pane)
    if (!shown) return null
    return (
      <span className={className ? `pk-value-change ${className}` : 'pk-value-change'} data-variant="text">
        <span className="pk-value-mark" data-change={shown.change}>
          <span className="sr-only">{statusLabels[shown.change]}: </span>
          {breakable(shown.value)}
        </span>
      </span>
    )
  }
  return (
    <span className={className ? `pk-value-change ${className}` : 'pk-value-change'} data-variant="text">
      {has(before) && (
        <del className="pk-value-mark" data-change="removed">
          <span className="sr-only">was </span>
          {breakable(before)}
        </del>
      )}
      {has(before) && has(after) && (
        <span className="pk-value-arrow" aria-hidden="true">
          →
        </span>
      )}
      {has(after) && (
        <ins className="pk-value-mark" data-change="added">
          <span className="sr-only">{has(before) ? ', now ' : 'now '}</span>
          {breakable(after)}
        </ins>
      )}
    </span>
  )
}
