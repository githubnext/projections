// The start card: the events that start the workflow, each with its filters.
import {classifyChange, isChanged} from '@githubnext/projections-renderer-kit'
import {ChangePills, EntityCard} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {entries, triggerEvents, type Entry, type TriggerEvent} from './model.js'
import {pills, shownMark, type Frame} from './pills.js'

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
      <dt>
        <ChangePills
          items={[
            {
              key: event.key,
              label: <code className="gha-code">{event.key}</code>,
              change: shownMark(whole ? event.mark : 'unchanged', frame, strength),
            },
          ]}
          label="Event"
        />
      </dt>
      {keys.map(key => {
        const items = entries(values(was, key), values(is, key), frame.side).map(entry =>
          whole ? {...entry, mark: 'unchanged' as const} : entry,
        )
        return items.length ? (
          <dd key={key} className="gha-filter">
            <span className="gha-filter-key">{filterWords[key] ?? key}</span>
            <ChangePills items={pills(items, frame, strength)} label={key} />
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
      label={shown.workflow ?? 'Workflow'}
      selected={frame.props.selectedId === row.id}
      onSelect={frame.props.onSelect}
      {...(frame.comparing ? {change: row, emphasis: strength} : {})}
      {...(mark ? {mark} : {})}
    >
      <p className="gha-meta">
        <span>Starts on</span>
      </p>
      <dl className="gha-facts gha-events">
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
