// The start card: the events that start the workflow, each with its filters.
import {classifyChange, isChanged} from '@githubnext/projections-renderer-kit'
import {EntityCard} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {entries, triggerEvents, type Entry, type TriggerEvent} from './model.js'
import {code, Single, Value, Values, type Frame} from './values.js'
import {Title} from './header.js'

/** Filters in words. */
const filterWords: Readonly<Record<string, string>> = {
  'branches-ignore': 'not branches',
  'tags-ignore': 'not tags',
  'paths-ignore': 'not paths',
  workflows: 'after',
}

/** One event and its filters; an event that arrives or leaves carries its filters with it, unmarked. */
function Event({
  event,
  was,
  is,
  frame,
  strength,
}: {
  event: Entry
  was?: TriggerEvent | undefined
  is?: TriggerEvent | undefined
  frame: Frame
  strength: number
}) {
  const keys = [...new Set([...(was?.filters ?? []), ...(is?.filters ?? [])].map(filter => filter.key))]
  const whole = event.mark === 'added' || event.mark === 'removed'
  const values = (side: TriggerEvent | undefined, key: string) =>
    (side?.filters.find(filter => filter.key === key)?.values ?? []).map(text => ({key: text, text}))
  return (
    <div className="gha-event">
      <dt className="gha-event-name">
        <Value mark={whole ? event.mark : 'unchanged'} frame={frame} strength={strength}>
          {code(event.key)}
        </Value>
      </dt>
      {keys.map(key => {
        const items = entries(values(was, key), values(is, key), frame.side).map(entry =>
          whole ? {...entry, mark: 'unchanged' as const} : entry,
        )
        return items.length ? (
          <dd key={key} className="gha-filter">
            <span className="gha-filter-key">{filterWords[key] ?? key}</span>
            <Values items={items} frame={frame} strength={strength} />
          </dd>
        ) : null
      })}
    </div>
  )
}

/** What starts the workflow: its name, then each event with its branches, paths, types, schedules or inputs. */
export function TriggerCard({row, frame}: {row: EntityChange<Entity>; frame: Frame}) {
  const strength = frame.strength(row)
  const before = triggerEvents(row.before ?? row.after),
    after = triggerEvents(row.after ?? row.before)
  const shown = frame.side === 'before' ? before : after
  const events = entries(
    before.events.map(event => ({key: event.event, text: JSON.stringify(event.filters)})),
    after.events.map(event => ({key: event.event, text: JSON.stringify(event.filters)})),
    frame.side,
  )
  const mark = frame.side === 'diff' && frame.comparing && isChanged(row) ? classifyChange(row) : undefined
  return (
    <EntityCard
      id={row.id}
      label={
        <Title kind="Triggers">
          {row.before && row.after && before.workflow !== after.workflow ? (
            <Single
              before={before.workflow ?? 'Workflow'}
              after={after.workflow ?? 'Workflow'}
              frame={frame}
              strength={strength}
              render={text => text}
            />
          ) : (
            (shown.workflow ?? 'Workflow')
          )}
        </Title>
      }
      selected={frame.props.selectedId === row.id}
      onSelect={frame.props.onSelect}
      // In the diff only a changed card reserves the status footer it shows; an unchanged one hugs its content. A pane
      // reserves it on every card, as it would with nothing to compare.
      {...(frame.comparing && (frame.side !== 'diff' || isChanged(row)) ? {change: row, emphasis: strength} : {})}
      {...(mark ? {mark} : {})}
      // Modified triggers say what changed inside; the card stays neutral so change colors never nest.
      holdsChanges={frame.comparing && row.status === 'modified' && (frame.side === 'diff' || strength > 0.01)}
    >
      <dl className="gha-events">
        {events.map(event => (
          <Event
            key={event.key}
            event={event}
            was={before.events.find(item => item.event === event.key)}
            is={after.events.find(item => item.event === event.key)}
            frame={frame}
            strength={strength}
          />
        ))}
      </dl>
    </EntityCard>
  )
}
