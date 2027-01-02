// A job card: its kind above its name, a line that sums it up (its runs, its policy, its timeout), its facts in one
// list whose names share a column (what it calls, runs on, its steps, what every run shares, how each run is named,
// its condition, whether it continues on error, environment, container and services), then its matrix's runs.
import type {ReactNode} from 'react'
import {classifyChange, isChanged, isDrawn} from '@githubnext/projections-renderer-kit'
import {BreakableText, EntityCard, Facts as FactList} from '@githubnext/projections-renderer-kit/react'
import type {Entity} from '@githubnext/projections-schemas'
import {contextAttribute, identifier, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {entries, hasExpression, jobData, revision, shortRef, type JobData} from './model.js'
import {matrixView, type MatrixView} from './grid.js'
import {runnerKey} from './runs.js'
import {Row, Single, Values, type Frame, type NeedsNote} from './values.js'
import type {Style} from './stage.js'
import {Spelled, Template} from './text.js'
import {Runs} from './matrix.js'
import {subtitle} from './header.js'
import {MatrixFacts, plural, summary} from './summary-line.js'

interface Item {
  key: string
  text: string
  /** Said in words rather than spelled as a label: a runner each run reads from its matrix. */
  prose?: boolean
}

const template = (job: JobData) => (job.name !== undefined && hasExpression(job.name) ? job.name : undefined)

/**
 * The actions a job's steps use, each with its version and how many steps use it. An action used at one version in each
 * revision is one entry, so a new version reads old → new; one used at several versions in either revision is an entry
 * per version, so none hides another.
 */
function actionItems(before: JobData, after: JobData): [Item[], Item[]] {
  const versions = (job: JobData, name: string) => job.actions.filter(use => use.action === name).length
  const several = new Set(
    [...before.actions, ...after.actions].map(use => use.action).filter(name => versions(before, name) > 1 || versions(after, name) > 1),
  )
  const items = (job: JobData) =>
    job.actions.map(use => ({
      key: several.has(use.action) ? `${use.action}@${use.ref ?? ''}` : use.action,
      text: `${use.action}${use.ref !== undefined ? `@${shortRef(use.ref)}` : ''}${use.count > 1 ? ` ×${use.count}` : ''}`,
    }))
  return [items(before), items(after)]
}

/**
 * An action as it reads: its name, then its version and count, quieter. Each breaks only between its words
 * (`BreakableText`), so a digest it is pinned by (`@sha256:…`) stays one token, whole on its line where one holds it.
 */
function action(text: string) {
  const times = text.lastIndexOf(' ×')
  const count = times >= 0 ? text.slice(times) : ''
  const rest = times >= 0 ? text.slice(0, times) : text
  const at = rest.lastIndexOf('@')
  const name = at > 0 ? rest.slice(0, at) : rest
  const ref = at > 0 ? rest.slice(at) : ''
  return (
    <code {...identifier} className="gha-code">
      <BreakableText text={name} {...(ref ? {next: ref} : {})} />
      {ref && (
        <span className="gha-quiet">
          <BreakableText text={ref} />
        </span>
      )}
      {count && <span className="gha-quiet">{count}</span>}
    </code>
  )
}

/**
 * Each service with the image it runs, then each port it maps and variable it sets, one item each, so a changed image or
 * port, or a variable set or no longer set, reads as that item changing.
 */
function serviceItems(job: JobData): Item[] {
  return job.services.flatMap(name => {
    const container = job.serviceContainers[name]
    return [
      {key: name, text: container?.image !== undefined ? `${name} ${container.image}` : name},
      ...(container?.ports ?? []).map(port => ({key: `${name}\u0000port ${port}`, text: `${name} port ${port}`})),
      ...(container?.env ?? []).map(key => ({key: `${name}\u0000env ${key}`, text: `${name} sets ${key}`})),
    ]
  })
}

/** The runner labels; one a run reads from its matrix says so, as the grid's rows or cells show each. */
function runnerItems(job: JobData): Item[] {
  const key = job.matrix?.runs ? runnerKey(job) : undefined
  return [
    ...job.runsOn.map(label => (key !== undefined ? {key: label, text: `each run's ${key}`, prose: true} : {key: label, text: label})),
    ...(job.runnerGroup !== undefined ? [{key: '#group', text: `group ${job.runnerGroup}`}] : []),
  ]
}

const spelled = (text: string) => (
  <code {...identifier} className="gha-code">
    <Spelled text={text} />
  </code>
)
/** How a runner label draws: in words when the job's items say it is (`Item.prose`), else spelled as a label. */
const runner = (items: readonly Item[]) => {
  const prose = new Set(items.filter(item => item.prose).map(item => item.text))
  return (text: string) => (prose.has(text) ? <span>{text}</span> : spelled(text))
}
/** The actions on one line, then how many steps run a command, as a muted note: counted, never listed. */
function Steps({before, after, frame, strength}: {before: JobData; after: JobData; frame: Frame; strength: number}) {
  const items = entries(...actionItems(before, after), frame.side)
  const was = before.commands,
    is = after.commands
  // The diff shows a count either revision has; a pane only its own.
  const counts = frame.side === 'diff' ? was > 0 || is > 0 : (frame.side === 'before' ? was : is) > 0
  if (!items.length && !counts) return null
  const words = (count: number) => (count > 0 ? `${items.length ? 'and ' : ''}${plural(count, 'run step', 'run steps')}` : undefined)
  return (
    <Row title="Steps">
      {items.length > 0 && <Values items={items} frame={frame} strength={strength} render={action} label="Steps" />}
      {counts && (
        <span className="gha-note">
          <Single before={words(was)} after={words(is)} frame={frame} strength={strength} render={text => text} />
        </span>
      )}
    </Row>
  )
}

/** The facts either revision has, in one list whose names share a column. */
function Facts({
  before,
  after,
  view,
  frame,
  strength,
}: {
  before: JobData
  after: JobData
  view: MatrixView | undefined
  frame: Frame
  strength: number
}) {
  const shown = frame.side === 'before' ? before : after
  const list = (title: string, read: (job: JobData) => Item[], render?: (text: string) => ReactNode) => {
    const items = entries(read(before), read(after), frame.side)
    return items.length ? (
      <Row key={title} title={title}>
        <Values items={items} frame={frame} strength={strength} label={title} {...(render ? {render} : {})} />
      </Row>
    ) : null
  }
  const single = (title: string, read: (job: JobData) => string | undefined, render: (text: string) => ReactNode) => {
    const present = frame.side === 'diff' ? read(before) !== undefined || read(after) !== undefined : read(shown) !== undefined
    return present ? (
      <Row key={title} title={title}>
        <Single before={read(before)} after={read(after)} frame={frame} strength={strength} render={render} />
      </Row>
    ) : null
  }
  return (
    <FactList className="gha-facts" label="Job facts">
      {single('Calls', job => job.uses, spelled)}
      {list('Runs on', runnerItems, runner([...runnerItems(before), ...runnerItems(after)]))}
      <Steps before={before} after={after} frame={frame} strength={strength} />
      <MatrixFacts view={view} frame={frame} strength={strength} />
      {single('Run name', template, text => (
        <Template text={text} />
      ))}
      {single('If', job => job.condition, spelled)}
      {single('Continue on error', job => job.continueOnError, spelled)}
      {single('Environment', job => job.environment, spelled)}
      {single('Container', job => job.container, spelled)}
      {list('Services', serviceItems)}
    </FactList>
  )
}

/** A job's key from its entity ID (`job:<key>`, percent-encoded). */
function jobKey(id: string): string {
  const key = id.replace(/^job:/u, '')
  try {
    return decodeURIComponent(key)
  } catch {
    return key
  }
}

/** Whether a card's note is drawn in a room that moves (`HiddenNeeds`): partway in or out, or about to go either way. */
export const movingNote = (note: NeedsNote | undefined): boolean =>
  note !== undefined && (note.shown ? note.presence < 1 : note.presence > 0)

/**
 * The needs of a job the Changes scope draws no card for, counted rather than drawn (`hiddenNeeds`): a note about the
 * view around the card (`contextAttribute`), not the job's change, so it reads the same at either end of a comparison.
 */
export function HiddenNeeds({note, beforeRuns}: {note: NeedsNote | undefined; beforeRuns: boolean}) {
  if (!note || (!note.presence && !note.shown)) return null
  const words = (
    <p className="gha-note gha-hidden-needs" {...{[contextAttribute]: ''}}>
      + {plural(note.count, 'more need', 'more needs')}, jobs not shown
    </p>
  )
  if (!movingNote(note)) return words
  // Partway in or out with a scope switch (or about to go), its room grows and shrinks with the move, its words fading
  // with it, and the gap above the runs it stands in for shrinks and grows the other way (`gha-needs-gap`). The card is
  // measured as the scope asked for draws it, from its copy (`ScopeMeasure`), so the layout doesn't follow the room.
  const room: Style = {gridTemplateRows: `${note.presence}fr auto`, '--gha-needs-absence': 1 - note.presence}
  return (
    <div className="gha-needs-room" data-gha-needs-room="" style={room}>
      <div className="gha-needs-clip" style={{opacity: note.presence}}>
        {words}
      </div>
      {beforeRuns && <div className="gha-needs-gap" />}
    </div>
  )
}

/** What a job is: a call to a reusable workflow, a matrix of runs, or a job. */
function kind(job: JobData): string {
  if (job.uses !== undefined) return 'Reusable workflow'
  return job.matrix ? 'Matrix job' : 'Job'
}

/** One job: its kind and name, what sums it up, its facts, and its matrix's runs. */
export function JobCard({row, frame}: {row: EntityChange<Entity>; frame: Frame}) {
  const strength = frame.strength(row)
  // A job that arrives or leaves is marked as a whole: what it holds is read from its one revision on both sides.
  const before = jobData(row.before ?? row.after),
    after = jobData(row.after ?? row.before)
  const entity = revision(row, frame.side)
  const shown = frame.side === 'before' ? before : after
  const changed = frame.comparing && isChanged(row)
  const mark = frame.side === 'diff' && changed ? classifyChange(row) : undefined
  // The job's key is its revision's entity ID: the row's ID is the comparison's change ID, kept for selection.
  const key = jobKey(entity.id)
  const view = matrixView(before, after, frame.side)
  const marked = changed ? strength : 0
  // A name both revisions have reads old → new when it changed; a job that arrives or leaves is marked as a whole.
  const name =
    row.before && row.after ? (
      <Single before={row.before.label} after={row.after.label} frame={frame} strength={marked} render={text => text} />
    ) : (
      entity.label
    )
  return (
    <EntityCard
      id={row.id}
      kind={kind(shown)}
      icon="job"
      label={name}
      subtitle={subtitle(summary(view, before, after, frame, marked))}
      {...(entity.label !== key ? {identifier: key} : {})}
      selected={frame.props.selectedId === row.id}
      onSelect={frame.props.onSelect}
      // In the diff only a changed card reserves the status footer it shows; an unchanged one hugs its content. A pane
      // reserves it on every card, as it would with nothing to compare.
      {...(frame.comparing && (frame.side !== 'diff' || isChanged(row)) ? {change: row, emphasis: strength} : {})}
      {...(mark ? {mark} : {})}
      // A modified job says what changed inside it; while it shows, the card stays neutral so change colors never nest.
      holdsChanges={changed && row.status === 'modified' && (frame.side === 'diff' || isDrawn(strength))}
      joinsChanges={frame.joined?.has(row.id)}
    >
      <Facts before={before} after={after} view={view} frame={frame} strength={marked} />
      <HiddenNeeds note={frame.hiddenNeeds?.get(row.id)} beforeRuns={view?.kind === 'grid'} />
      {view?.kind === 'grid' && <Runs view={view} frame={frame} job={key} />}
    </EntityCard>
  )
}
