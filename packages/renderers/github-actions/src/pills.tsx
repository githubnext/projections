// What every card reads (the frame) and draws (marked pills, fact rows, one value that may change).
import type {ReactNode} from 'react'
import {ValueChange, type PillItem, type RendererProps} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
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

/** Entries as pills: arriving or leaving with their sign and hue, changed in place as old → new. */
export function pills(items: readonly Entry[], frame: Frame, strength: number, code = true): PillItem[] {
  const label = (text: string) => (code ? <code className="gha-code">{text}</code> : <span>{text}</span>)
  return items.map(entry => {
    if (frame.side === 'diff' && entry.mark === 'modified' && entry.was !== undefined) {
      return {key: entry.key, label: <ValueChange layout="inline" before={label(entry.was)} after={label(entry.text)} />}
    }
    return {key: entry.key, label: label(entry.text), change: shownMark(entry.mark, frame, strength)}
  })
}

/** One fact of a card: its name, then its value. */
export function Row({title, children}: {title: string; children: ReactNode}) {
  return (
    <div className="gha-fact">
      <dt>{title}</dt>
      <dd>{children}</dd>
    </div>
  )
}

/** One value that may change: old → new in the diff, the side's own in a pane. */
export function Single({
  before,
  after,
  frame,
  render,
}: {
  before?: string | undefined
  after?: string | undefined
  frame: Frame
  render: (text: string) => ReactNode
}) {
  const shown = frame.side === 'before' ? before : after
  if (frame.side === 'diff' && before !== after) {
    return (
      <ValueChange
        layout="inline"
        before={before !== undefined ? render(before) : undefined}
        after={after !== undefined ? render(after) : undefined}
      />
    )
  }
  return shown === undefined ? null : <>{render(shown)}</>
}
