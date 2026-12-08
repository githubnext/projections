import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {describeChange} from '@githubnext/projections-renderer-kit'
import {ChangeGlyph, ValueChange} from '@githubnext/projections-renderer-kit/react'
import {Breakable} from './measure.js'
import {textMetrics} from './text.js'
import {rowShows, type ChangeLine} from './change-lines.js'
import {typeChange} from './types.js'
import type {DatabaseTransition} from './transition.js'

/** How a card draws its text in lines (the layout's `lines`). */
export type Wrap = DatabaseTransition['lines']
/** Whether a slot of `height` holds one line: then its text is drawn whole on it. */
export const oneLine = (height: number) => height <= 2 * textMetrics.rowPad + textMetrics.line + 0.5

/**
 * A column row's status as its icon alone, tinted and faded with emphasis, in
 * a fixed two-character cell reserved on every row so names and types keep
 * nearly all their room. A renamed and changed column shows the change's icon
 * (its new name already shows the rename). The word stays in the DOM for
 * assistive technology, and as the cell's tooltip; table headers show it.
 */
export function GlyphStatus({change, emphasis}: {change: EntityChange<Entity>; emphasis: number}) {
  return <ChangeGlyph className="database-glyph" change={change} emphasis={emphasis} description={describeColumn(change)} />
}

/** A column's change in words, with its type change: `Modified, type varchar(120) to varchar(200)`. */
export function describeColumn(change: EntityChange<Entity>): string {
  const retyped = typeChange(change)
  return retyped ? `${describeChange(change)}, ${retyped}` : describeChange(change)
}

/**
 * A row's change lines in the diff, each in its own row slot under the row:
 * what changed in words (`Type changed`, `Made required`), then the old value
 * struck through, right under the new one the row shows. A new value the row
 * doesn't show follows the old one. A list's change (`ChangeLine.members`) shows
 * the members it gained and lost instead, as the kit draws a list's change.
 */
export function ChangeLines({
  lines,
  shows,
  slots,
  wrap,
}: {
  lines: readonly ChangeLine[]
  shows: (value: string) => boolean
  /** Each line's slot height: a taller slot wraps, the word first and each value whole under it. */
  slots: readonly number[]
  wrap: Wrap
}) {
  return lines.map((line, index) => {
    const shown = rowShows(line, shows)
    const fits = oneLine(slots[index] ?? 0)
    const value = (text: string | undefined) =>
      text === undefined ? undefined : <Breakable lines={wrap('type', text, fits, 'pill')} text={text} />
    return (
      <span key={line.key} className={`database-slot database-change-line${fits ? '' : ' wrapped'}`}>
        <span className="database-change-word">{line.word}</span>
        {(line.before !== undefined || line.after !== undefined) && (
          <ValueChange
            code
            layout={fits ? 'inline' : 'stacked'}
            before={value(line.before)}
            after={shown ? undefined : value(line.after)}
            members={line.members}
            memberLabel={member => <Breakable lines={wrap('type', member, fits, 'pill')} text={member} />}
            className="database-change-values"
          />
        )}
        {shown && <span className="sr-only">, now {line.after}</span>}
      </span>
    )
  })
}
