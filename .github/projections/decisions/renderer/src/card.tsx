import type {ReactNode} from 'react'
import {fieldLines, type ChangeClassification, type ComparisonModel, type Entity} from '@githubnext/projections-sdk/kit'
import {ownViewChange} from '@githubnext/projections-sdk/renderer'
import {
  ChangeStatus,
  EntityCard,
  Fact,
  Facts,
  Identifier,
  ListChangeMark,
  ProseDiff,
  RelationshipList,
  ValueChange,
  ValueList,
  useSelectControl,
  type ValueItem,
} from '@githubnext/projections-sdk/kit/react'
import {CODE_KEYWORD, DRAWN_FIELDS, KIND_WORDS, LABELS, NO_DECISION, STATUS_WORDS} from './constants.js'
import {alternativeText, pathId, recordOf, same, type Alternative, type DecisionRecord} from './data.js'

type Row = ComparisonModel['entities'][number]

/** A path a card lists: its row in the comparison, if the extraction has one, and whether this card presents it. */
export interface GovernedPath {
  row?: Row | undefined
  /** This card is the one that carries the path's ID (the first drawn record that governs it), selectable on it. */
  presents: boolean
}

export interface CardProps {
  row: Row
  /** Diff mode: the record's change, marked on its card. */
  mark?: ChangeClassification | undefined
  /** Diff mode and held panes: changed values show as changes (old and new). */
  changes: boolean
  /** Every record's title by ID, for the records this one supersedes, is superseded by and links to. */
  titles: ReadonlyMap<string, string>
  /** The paths this record governs, by glob. */
  paths: (glob: string) => GovernedPath
  emphasis: (row: Row) => number
  selectedId: string | null
  onSelect: (id: string) => void
}

/** One member of a list field as both revisions have it: in both, only one, or (`was`) changed in place. */
interface Member<T> {
  key: string
  value: T
  change: ChangeClassification
  was?: T
}

/**
 * A list field's members as the card shows them: After's (or the one revision's) in order, then those only Before had.
 * Members are matched by `key`; one both have but changed (a reworded alternative) is modified, with its old value.
 */
function members<T>(
  was: readonly T[] | undefined,
  now: readonly T[] | undefined,
  key: (value: T) => string,
  comparing: boolean,
): Member<T>[] {
  const shown = now ?? was ?? []
  if (!comparing || !was || !now) return shown.map(value => ({key: key(value), value, change: 'unchanged'}))
  const before = new Map(was.map(value => [key(value), value]))
  const after = new Set(now.map(key))
  const kept = now.map((value): Member<T> => {
    const old = before.get(key(value))
    if (old === undefined) return {key: key(value), value, change: 'added'}
    return same(old, value) ? {key: key(value), value, change: 'unchanged'} : {key: key(value), value, change: 'modified', was: old}
  })
  const gone = was.filter(value => !after.has(key(value))).map((value): Member<T> => ({key: key(value), value, change: 'removed'}))
  return [...kept, ...gone]
}

const word = (words: Record<string, string>, value: string) => words[value] ?? value

/** A keyword as words, or as code where it is code. */
const keyword = (value: string): ReactNode => (CODE_KEYWORD.test(value) ? <Identifier>{value}</Identifier> : value)

/**
 * One decision record as a card: its kind and ID over its title, its Decision text as prose, then all of its front
 * matter as facts: status, date, the records it supersedes, is superseded by and links to (each with its title), the
 * paths it governs, its keywords and file, then its rejected alternatives, each with its reason. In a comparison a
 * changed value shows its old and new value, a list the members it gained and lost, and the Decision a word diff; a
 * governed path whose files changed says so, though the record didn't change.
 */
export function DecisionCard(props: CardProps) {
  const {row, changes, titles} = props
  const was = row.before ? recordOf(row.before) : undefined
  const now = row.after ? recordOf(row.after) : undefined
  const shown = now ?? was
  if (!shown) return null
  const comparing = changes && was !== undefined && now !== undefined
  const scalar = (key: 'status' | 'date' | 'file', words?: Record<string, string>, font?: 'code'): ReactNode => {
    const read = (value: string | undefined) => {
      if (!value) return undefined
      return words ? word(words, value) : value
    }
    if (comparing && was[key] !== now[key]) return <ValueChange variant="text" before={read(was[key])} after={read(now[key])} font={font} />
    return read(shown[key])
  }
  const reference = (id: string): ReactNode => {
    const title = titles.get(id)
    return (
      <>
        <Identifier>{id}</Identifier>
        {title && ` ${title}`}
      </>
    )
  }
  const list = (
    key: 'supersedes' | 'supersededBy' | 'links' | 'keywords',
    label: string,
    render: (value: string) => ReactNode,
    options: {layout: 'inline' | 'stack'; font?: 'code'},
  ) => {
    const items = members(was?.[key], now?.[key], value => value, comparing)
    if (!items.length) return null
    const values: ValueItem[] = items.map(item => ({key: item.key, label: render(item.value), change: item.change}))
    return (
      <Fact label={label}>
        <ValueList label={label} items={values} layout={options.layout} font={options.font} sign={false} />
      </Fact>
    )
  }
  const alternatives = members<Alternative>(was?.alternatives, now?.alternatives, item => item.alternative, comparing)
  const others = comparing ? fieldLines(row).filter(line => !DRAWN_FIELDS.has(line.key)) : []
  const kindWord = word(KIND_WORDS, shown.kind)
  const kind =
    comparing && was.kind !== now.kind ? <ValueChange variant="text" before={word(KIND_WORDS, was.kind)} after={kindWord} /> : kindWord
  const title = comparing && was.title !== now.title ? <ValueChange variant="text" before={was.title} after={now.title} /> : shown.title
  // A changed path another card presents is shown here too, its change on its row: the card presents it as well.
  const aliases = changes
    ? [...new Set([...(was?.paths ?? []), ...(now?.paths ?? [])])].flatMap(glob => {
        const path = props.paths(glob)
        return path.row && !path.presents && path.row.status !== 'unchanged' ? [path.row.id] : []
      })
    : []
  return (
    <EntityCard
      id={row.id}
      aliases={aliases.length ? aliases : undefined}
      kind={kind}
      aside={<Identifier>{shown.id}</Identifier>}
      label={title}
      selected={props.selectedId === row.id}
      onSelect={props.onSelect}
      change={row}
      emphasis={props.emphasis(row)}
      mark={props.mark}
    >
      {/* Carried by its card across a change of scope: the page's glide measures the cards, not every line of text. */}
      <div className="dc-body" {...ownViewChange}>
        <p className="dc-decision">
          {shown.decision || was?.decision ? (
            <ProseDiff before={comparing ? was.decision : undefined} after={shown.decision} />
          ) : (
            <span className="dc-quiet">{NO_DECISION}</span>
          )}
        </p>
        <Facts>
          <Fact label={LABELS.status}>{scalar('status', STATUS_WORDS)}</Fact>
          {(shown.date || was?.date) && <Fact label={LABELS.date}>{scalar('date')}</Fact>}
          {list('supersedes', LABELS.supersedes, reference, {layout: 'stack'})}
          {list('supersededBy', LABELS.supersededBy, reference, {layout: 'stack'})}
          {list('links', LABELS.links, value => (titles.has(value) ? reference(value) : <Identifier>{value}</Identifier>), {
            layout: 'stack',
          })}
          <Paths {...props} was={was} now={now} comparing={comparing} />
          {list('keywords', LABELS.keywords, keyword, {layout: 'inline'})}
          <Fact label={LABELS.file} font="code">
            {scalar('file', undefined, 'code')}
          </Fact>
          {others.map(line => (
            <Fact key={line.key} label={line.key}>
              <ValueChange variant="text" before={line.before} after={line.after} members={line.members} font="code" />
            </Fact>
          ))}
        </Facts>
        {alternatives.length > 0 && (
          <section className="dc-alternatives" aria-label={LABELS.alternatives}>
            <h4 className="dc-heading">{LABELS.alternatives}</h4>
            <ValueList
              label={LABELS.alternatives}
              layout="lines"
              sign={false}
              items={alternatives.map(item => ({
                key: item.key,
                label: alternativeText(item.value),
                change: item.change,
                ...(item.was ? {was: alternativeText(item.was)} : {}),
              }))}
            />
          </section>
        )}
      </div>
    </EntityCard>
  )
}

/**
 * The paths a record governs, one row each. The card that presents a path carries its ID, so selecting the path
 * selects that row. A path whose entity changed states its change: newly governed, no longer governed, or (modified)
 * its files changed, with how their count and contents digest changed.
 */
function Paths(props: CardProps & {was?: DecisionRecord | undefined; now?: DecisionRecord | undefined; comparing: boolean}) {
  const items = members(props.was?.paths, props.now?.paths, value => value, props.comparing)
  if (!items.length) return null
  return (
    <Fact label={LABELS.paths}>
      <RelationshipList label={LABELS.paths}>
        {items.map(item => {
          const path = props.paths(item.value)
          const changed = props.changes && path.row !== undefined && path.row.status !== 'unchanged' ? path.row : undefined
          const content = (
            <>
              <span className="dc-path">
                <GlobMark glob={item.value} change={item.change} />
                {changed && <ChangeStatus change={changed} emphasis={props.emphasis(changed)} />}
              </span>
              {changed?.status === 'modified' && <PathChange row={changed} />}
            </>
          )
          if (!path.presents || !path.row) {
            return (
              <li key={item.key} className="dc-path-row">
                {content}
              </li>
            )
          }
          const id = pathId(item.value)
          return (
            <PathRow key={item.key} id={id} selected={props.selectedId === id} onSelect={props.onSelect}>
              {content}
            </PathRow>
          )
        })}
      </RelationshipList>
    </Fact>
  )
}

/** A path row the card presents: an item of its own, marked with the path's ID, that selects it. */
function PathRow({id, selected, onSelect, children}: {id: string; selected: boolean; onSelect: (id: string) => void; children: ReactNode}) {
  const selectControl = useSelectControl()
  return (
    <li className={selected ? 'pk-relationship selected' : 'pk-relationship'} data-entity-id={id} data-projections-unit="">
      <button type="button" {...selectControl(selected)} onClick={() => onSelect(id)}>
        {children}
      </button>
    </li>
  )
}

/** A glob, marked as gained or lost where the record's list changed. */
function GlobMark({glob, change}: {glob: string; change: ChangeClassification}) {
  if (change === 'added' || change === 'removed') {
    return (
      <ListChangeMark change={change} sign={false}>
        <Identifier>{glob}</Identifier>
      </ListChangeMark>
    )
  }
  return <Identifier>{glob}</Identifier>
}

/** How a governed path's files changed: their count and their contents' digest, old and new. */
function PathChange({row}: {row: Row}) {
  const data = (entity: Entity | undefined) => entity?.data ?? {}
  const [before, after] = [data(row.before), data(row.after)]
  const changed = (key: string) => !same(before[key], after[key])
  const text = (value: unknown) => (typeof value === 'string' || typeof value === 'number' ? String(value) : undefined)
  return (
    <span className="dc-path-change">
      {changed('files') && (
        <span className="dc-path-fact">
          <span className="dc-path-label">{LABELS.files}</span>
          <ValueChange variant="text" before={text(before.files)} after={text(after.files)} />
        </span>
      )}
      {changed('contents') && (
        <span className="dc-path-fact">
          <span className="dc-path-label">{LABELS.contents}</span>
          <ValueChange variant="text" font="code" before={text(before.contents)} after={text(after.contents)} />
        </span>
      )}
    </span>
  )
}
