// A job card: its name, how each run is named, its runner, timeout, condition and actions, and its matrix.
import type {ReactNode} from 'react'
import {classifyChange, isChanged} from '@githubnext/projections-renderer-kit'
import {ChangePills, EntityCard, ValueChange} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {asText, entries, hasExpression, jobData, revision, shortRef, type JobData} from './model.js'
import {matrixView} from './grid.js'
import {runnerKey} from './runs.js'
import {pills, Row, Single, type Frame} from './pills.js'
import {Spelled, Template} from './text.js'
import {Matrix} from './matrix.js'

interface Item {
  key: string
  text: string
}

const minutes = (value: unknown) => (typeof value === 'number' ? `${value} min` : asText(value))
const timeout = (job: JobData) => (job.timeoutMinutes !== undefined ? minutes(job.timeoutMinutes) : undefined)

/** The actions a job's steps use, each with its version and how many steps use it. */
const actionItems = (job: JobData): Item[] =>
  job.actions.map(use => ({
    key: use.action,
    text: `${use.action}${use.ref !== undefined ? `@${shortRef(use.ref)}` : ''}${use.count > 1 ? ` ×${use.count}` : ''}`,
  }))

/** The runner labels; one a run reads from its matrix says so, as the grid's rows or cells show each. */
function runnerItems(job: JobData): Item[] {
  const key = job.matrix?.runs ? runnerKey(job) : undefined
  return [
    ...job.runsOn.map(label => ({key: label, text: key !== undefined ? `each run's ${key}` : label})),
    ...(job.runnerGroup !== undefined ? [{key: '#group', text: `group ${job.runnerGroup}`}] : []),
  ]
}

const code = (text: string) => (
  <code className="gha-code">
    <Spelled text={text} />
  </code>
)

/** The facts a card shows when either revision has them: one value, or a list as pills. */
function Facts({before, after, frame, strength}: {before: JobData; after: JobData; frame: Frame; strength: number}) {
  const shown = frame.side === 'before' ? before : after
  const list = (title: string, read: (job: JobData) => Item[]) => {
    const items = entries(read(before), read(after), frame.side)
    return items.length ? (
      <Row key={title} title={title}>
        <ChangePills items={pills(items, frame, strength)} label={title} />
      </Row>
    ) : null
  }
  const single = (title: string, read: (job: JobData) => string | undefined, render: (text: string) => ReactNode) => {
    const present = frame.side === 'diff' ? read(before) !== undefined || read(after) !== undefined : read(shown) !== undefined
    return present ? (
      <Row key={title} title={title}>
        <Single before={read(before)} after={read(after)} frame={frame} render={render} />
      </Row>
    ) : null
  }
  return (
    <dl className="gha-facts">
      {single('Calls', job => job.uses, code)}
      {list('Runs on', runnerItems)}
      {single('If', job => job.condition, code)}
      {single('Environment', job => job.environment, code)}
      {single('Container', job => job.container, code)}
      {list('Services', job => job.services.map(name => ({key: name, text: name})))}
      {list('Steps', actionItems)}
      <Commands before={before} after={after} frame={frame} />
    </dl>
  )
}

/** How many steps run a command, after the actions: counted, never listed. */
function Commands({before, after, frame}: {before: JobData; after: JobData; frame: Frame}) {
  const words = (count: number) => `${count} run ${count === 1 ? 'step' : 'steps'}`
  const was = before.commands,
    is = after.commands
  if (!was && !is) return null
  return (
    <Row title={before.actions.length || after.actions.length ? '' : 'Steps'}>
      {frame.side === 'diff' && was !== is ? (
        <ValueChange layout="inline" before={words(was)} after={words(is)} />
      ) : (
        <span className="gha-muted">{words(frame.side === 'before' ? was : is)}</span>
      )}
    </Row>
  )
}

/** One job: its name, how each run is named, its runner, timeout, condition and actions, and its matrix. */
export function JobCard({row, frame}: {row: EntityChange<Entity>; frame: Frame}) {
  const strength = frame.strength(row)
  // A job that arrives or leaves is marked as a whole: what it holds is read from its one revision on both sides.
  const before = jobData(row.before ?? row.after),
    after = jobData(row.after ?? row.before)
  const entity = revision(row, frame.side)
  const shown = frame.side === 'before' ? before : after
  const changed = frame.comparing && isChanged(row)
  const mark = frame.side === 'diff' && changed ? classifyChange(row) : undefined
  const renamed = frame.side === 'diff' && row.before && row.after && row.before.label !== row.after.label
  const key = row.id.replace(/^job:/u, '')
  const matrix = matrixView(before, after, frame.side)
  const template = shown.name !== undefined && hasExpression(shown.name) ? shown.name : undefined
  const marked = changed ? strength : 0
  return (
    <EntityCard
      id={row.id}
      label={renamed ? <ValueChange layout="inline" before={row.before?.label} after={row.after?.label} /> : entity.label}
      {...(entity.label !== key ? {identifier: key} : {})}
      selected={frame.props.selectedId === row.id}
      onSelect={frame.props.onSelect}
      {...(frame.comparing ? {change: row, emphasis: strength} : {})}
      {...(mark ? {mark} : {})}
    >
      <p className="gha-meta">
        <span>{shown.uses !== undefined ? 'Reusable workflow' : shown.matrix ? 'Matrix job' : 'Job'}</span>
        {(timeout(before) !== undefined || timeout(after) !== undefined) && (
          <span className="gha-timeout" title="timeout-minutes">
            <span className="sr-only">Timeout </span>
            <Single before={timeout(before)} after={timeout(after)} frame={frame} render={text => text} />
          </span>
        )}
      </p>
      {template !== undefined && (
        <p className="gha-template" title={template}>
          <span className="gha-muted">Each run is named </span>
          <Template text={template} />
        </p>
      )}
      <Facts before={before} after={after} frame={frame} strength={marked} />
      {matrix && <Matrix view={matrix} frame={frame} strength={marked} job={key} />}
    </EntityCard>
  )
}
