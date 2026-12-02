// What every card reads (the frame) and how it writes values: plain text, identifiers in monospace, each change in its
// hue with its sign, struck through when it leaves, old → new when it changes in place. No pills: a card reads as text.
import type {ReactNode} from 'react'
import {Fact, ValueChange, ValueList, ValueMark, type RendererProps, type ValueItem} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entry, Mark, Side} from './model.js'

/** What every card reads: the host's props, the revision shown and how strongly a change shows. */
export interface Frame {
  props: RendererProps
  side: Side
  comparing: boolean
  /** A change's emphasis in this frame: 0 at the endpoints, with highlighting off, and for unchanged items. */
  strength: (row: EntityChange<Entity>) => number
}

/** A mark as this frame shows it: the diff marks everything; a side-by-side pane tints only while emphasized. */
export function shownMark(mark: Mark, frame: Frame, strength: number): Mark {
  if (frame.side === 'diff') return mark
  return strength <= 0.01 ? 'unchanged' : mark
}

/** Text as code (an identifier, a path, a value) or as words. */
export const code = (text: string) => (
  <code {...identifier} className="gha-code">
    {text}
  </code>
)

const words: Partial<Record<Mark, string>> = {added: 'added: ', removed: 'removed: '}

/** A shown mark in words, for assistive technology: what color and dashes say. */
export const spoken = (mark: Mark) => (mark === 'unchanged' ? '' : (words[mark] ?? 'changed: '))

/** How strongly a change shows in this frame: the diff follows the host's highlighting, a pane the job's emphasis. */
const emphasisIn = (frame: Frame, strength: number) => (frame.side === 'diff' ? frame.props.highlighting : strength)

/** One value, marked (the kit's `ValueMark`): its sign in the diff (a pane hides it), its change in words. */
export function Value({mark, frame, strength, children}: {mark: Mark; frame: Frame; strength: number; children: ReactNode}) {
  const shown = shownMark(mark, frame, strength)
  return (
    <ValueMark change={shown} sign={frame.side === 'diff'} emphasis={emphasisIn(frame, strength)}>
      {children}
    </ValueMark>
  )
}

/** A value that changed in place, as text: the old one struck through, then the new one. */
export function Changed({before, after}: {before: ReactNode; after: ReactNode}) {
  return <ValueChange variant="text" before={before} after={after} />
}

/** One entry as it reads in this frame: old → new in the diff when it changed in place, else marked. */
export function EntryValue({
  entry,
  frame,
  strength,
  render = code,
}: {
  entry: Entry
  frame: Frame
  strength: number
  render?: (text: string) => ReactNode
}) {
  if (frame.side === 'diff' && entry.mark === 'modified' && entry.was !== undefined) {
    return <Changed before={render(entry.was)} after={render(entry.text)} />
  }
  return (
    <Value mark={entry.mark} frame={frame} strength={strength}>
      {render(entry.text)}
    </Value>
  )
}

/** Entries as text (the kit's `ValueList`): on one line, comma-separated, or one per line. */
export function Values({
  items,
  frame,
  strength,
  render = code,
  list = false,
  separator = ',',
  label,
}: {
  items: readonly Entry[]
  frame: Frame
  strength: number
  render?: (text: string) => ReactNode
  list?: boolean
  /** Between items on a line: a comma, or a middot for pairs that hold spaces of their own. */
  separator?: ',' | '·'
  /** The list's accessible name. */
  label: string
}) {
  const values: ValueItem[] = items.map(entry =>
    frame.side === 'diff' && entry.mark === 'modified' && entry.was !== undefined
      ? {key: entry.key, label: render(entry.text), was: render(entry.was), change: 'modified'}
      : {key: entry.key, label: render(entry.text), change: shownMark(entry.mark, frame, strength)},
  )
  return (
    <ValueList
      items={values}
      label={label}
      layout={list ? 'stack' : 'inline'}
      separator={separator === '·' ? 'dot' : 'comma'}
      sign={frame.side === 'diff'}
      emphasis={emphasisIn(frame, strength)}
    />
  )
}

/** One fact of a card (the kit's `Fact`): its name, then its value, on one baseline. */
export function Row({title, children}: {title: string; children: ReactNode}) {
  return <Fact label={title}>{children}</Fact>
}

/** One value that may change: old → new in the diff, the side's own in a pane. */
export function Single({
  before,
  after,
  frame,
  strength,
  render,
}: {
  before?: string | undefined
  after?: string | undefined
  frame: Frame
  /** The job's emphasis: a pane tints a value that differs from the other revision only while it's emphasized. */
  strength: number
  render: (text: string) => ReactNode
}) {
  const shown = frame.side === 'before' ? before : after
  // A pane tints a value that differs only while the change shows; at rest it reads as with nothing to compare.
  if (frame.side !== 'diff' && before !== after && shown !== undefined && strength > 0.01) {
    const other = frame.side === 'before' ? after : before
    const mark: Mark = other === undefined ? (frame.side === 'before' ? 'removed' : 'added') : 'modified'
    return (
      <Value mark={mark} frame={frame} strength={strength}>
        {render(shown)}
      </Value>
    )
  }
  if (frame.side === 'diff' && before !== after) {
    if (before === undefined || after === undefined) {
      const text = before ?? after ?? ''
      return (
        <Value mark={before === undefined ? 'added' : 'removed'} frame={frame} strength={1}>
          {render(text)}
        </Value>
      )
    }
    return <Changed before={render(before)} after={render(after)} />
  }
  return shown === undefined ? null : <>{render(shown)}</>
}
